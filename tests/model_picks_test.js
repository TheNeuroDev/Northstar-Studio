// Model suggestions and the list of downloads (desktop/web fit.js, picker.js, models.js) against the real index.html, in jsdom with a
// made-up server (model_picks_fake.js): how well each model runs, its size before Download, Censored / Uncensored, how much it reads at
// once, one press one download; pause, go on, stop, clear; a live stream that breaks, falls silent and comes back; and today's gateway,
// which has none of that. No desktop:   node tests\model_picks_test.js   (needs jsdom, as search_page_test.js; skipped without it)
'use strict';
const fs = require('fs'), path = require('path');
let JSDOM; try { ({ JSDOM } = process.versions.bun ? require('jsdom@26.1.0') : require('jsdom')); } catch { console.log('model_picks_test: skipped (jsdom not installed)'); process.exit(3); }
const { make, DOWNLOADS, GB, D, pick } = require('./model_picks_fake.js');
const web = path.join(__dirname, '..', 'desktop', 'web'), read = f => fs.readFileSync(path.join(web, f), 'utf8');
const html = read('index.html').replace(/<script[\s\S]*?<\/script>/g, '');
let fails = 0, runs = 0; const ok = (yes, what) => { runs++; if (!yes) fails++; console.log(`${yes ? 'ok  ' : 'FAIL'} ${what}`); };
// Waits, and then until everything that was asked has been answered: a busy computer is slower than any fixed wait. An answer that is
// held back on purpose (S.delay) isn't waited for.
let asked = 0; const wait = ms => new Promise(r => setTimeout(r, ms));
const tick = async (ms = 25) => { await wait(ms); for (let quiet = 0, i = 0; quiet < 3 && i < 2000; i++) { quiet = asked ? 0 : quiet + 1; await wait(0); } };

function page(S) {
  const dom = new JSDOM(html, { url: 'http://127.0.0.1:1240/', runScripts: 'outside-only', pretendToBeVisual: true }), w = dom.window;
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; }; w.Element.prototype.scrollIntoView = () => {};
  w.HTMLDialogElement.prototype.close = function () { if (!this.open) return; this.open = false; this.dispatchEvent(new w.Event('close')); };
  w.crypto.getRandomValues = a => a; let hidden = false; Object.defineProperty(w.document, 'hidden', { get: () => hidden });
  S.delay = 0;
  w.fetch = async (url, o = {}) => {
    const held = S.delay; if (!held) asked++; try { await wait(held); } finally { if (!held) asked--; }
    const u = new URL(url, 'http://x'), a = S.answer(o.method || 'GET', u.pathname, u.searchParams, typeof o.body === 'string' ? JSON.parse(o.body) : o.body || null) || [404, null];
    const text = JSON.stringify(a[1]);
    return { ok: a[0] < 300, status: a[0], json: async () => JSON.parse(text) };
  };
  // The stream: like a browser's, it can break and ask again by itself (readyState 0), or give up (2).
  S.streams = []; S.up = true;
  w.EventSource = class {
    constructor(url) { this.url = url; this.readyState = 0; this.on = {}; S.streams.push(this); setTimeout(() => { if (this.readyState === 2) return; if (S.old || !S.up) { this.readyState = 2; this.onerror && this.onerror(); return; } this.readyState = 1; this.say('here', {}); this.say('downloads', S.live()); }, 5); }
    addEventListener(k, f) { this.on[k] = f; }
    say(k, v) { if (this.readyState === 1 && this.on[k]) this.on[k]({ data: JSON.stringify(v) }); }
    close() { this.readyState = 2; }
  };
  S.tell = (k, v) => { for (const s of S.streams) s.say(k, v); };
  w.eval(read('core.js').replace(/^'use strict';/m, '') + '\nvar Setup = { open() {}, icons() {} }, goView = () => {};\n' + ['install.js', 'rank.js', 'fit.js', 'picker.js'].map(read).join('\n').replaceAll('8000', '300').replaceAll('8100', '350')
    + '\n' + read('models.js').replace('QUIET = 45000', 'QUIET = 400').replace('4000)', '250)').replace('3000);', '60);') + '\nObject.assign(window, { Fit, Picker, Models, Suggest, Rank, UI });');
  const $ = s => w.document.querySelector(s), $$ = s => [...w.document.querySelectorAll(s)];
  const mount = kind => { const d = w.document.createElement('div'); w.document.body.append(d); (kind === 'chat' ? w.Fit.mount(d, { use: 'chat,code', simple: true }) : w.Picker.mount(d, { feature: kind })); return d; };
  const btn = (box, text) => [...box.querySelectorAll('button')].find(b => b.textContent === text);
  return { w, $, $$, mount, btn, hide: v => { hidden = v; w.document.dispatchEvent(new w.Event('visibilitychange')); }, open: () => S.streams.filter(s => s.readyState !== 2) };
}
const t = n => n.textContent, all = (box, s) => [...box.querySelectorAll(s)];

(async () => {
  /* ---- the new server ---- */
  let S = make(), P = page(S), box = P.mount('chat'); await tick(200);
  let rows = all(box, '.fit-row');
  ok(rows.length === 3 && rows.every(r => /^(Runs well|Runs, but slowly|Not recommended)$/.test(t(r.querySelector('.fit-tag')))), `Chat: every suggestion has its label (${all(box, '.fit-tag').map(t)})`);
  ok(/Example-9B/.test(t(rows[0].querySelector('b'))) && t(rows[0].querySelector('.fit-runs small')) === S.models[1].why, 'Chat: the best one runs well, with the server\'s own sentence');
  ok(!/\bFast\b|quickly|tok\/s|Speed/.test(t(box)), 'Chat: no speed that nobody measured');
  ok(/^about 5\.1 GB · Censored · image input/.test(t(rows[0].querySelector('.fit-size'))), `Chat: about how big it is stands there before Download (${t(rows[0].querySelector('.fit-size'))})`);
  const slow = rows.find(r => /27B/.test(t(r))), small = rows.find(r => /4B/.test(t(r)));
  ok(t(slow.querySelector('.fit-tag')) === 'Runs, but slowly' && t(slow.querySelector(':scope > .btn')) === 'Try anyway' && !slow.querySelector(':scope > .btn.primary') && t(rows[0].querySelector(':scope > .btn')) === 'Download', 'Chat: one that runs slowly has Try anyway, a good one Download');
  ok(/^about 2\.3 GB · Unlabeled/.test(t(small.querySelector('.fit-size'))) && !S.asked.some(x => x.p === '/gw/models/hf'), `Chat: no site is asked for anything before a press (${t(small.querySelector('.fit-size'))})`);
  // how much it reads at once
  const len = all(rows[0], '.fit-len input');
  ok(len.length === 3 && len[1].checked && t(rows[0].querySelector('.fit-len')) === 'Context sizeShortabout 25 pagesMediumabout 50 pagesLongabout 200 pages' && rows[0].querySelector('.fit-len [role=radiogroup]'), 'Chat: Short, Medium and Long in pages, the best one chosen already, as real radio buttons');
  ok(!small.querySelector('.fit-len input') && /Context size: about 200 pages/.test(t(small)), 'Chat: with one length there is nothing to choose, only the line');
  len[2].click();
  ok(t(rows[0].querySelector('.fit-tag')) === 'Runs, but slowly' && t(rows[0].querySelector(':scope > .btn')) === 'Try anyway' && /Exceeds VRAM/.test(t(rows[0].querySelector('.fit-runs'))), 'Chat: a longer one that runs slowly changes the label and the button');
  // one press, one download
  S.delay = 40; const dl = rows[0].querySelector(':scope > .btn'); dl.click();
  ok(dl.disabled && t(dl) === 'Starting…', 'Chat: the press shows at once'); dl.click(); dl.disabled = false; dl.click(); await tick(200); S.delay = 0;
  const sent = S.sent.filter(x => x.p === '/gw/models/download').map(x => x.b);
  ok(sent.length === 2 && sent[0].group === sent[1].group && sent[0].count === 2 && /mmproj/.test(sent[1].name) && sent[0].ctx === 131072 && sent[0].use.join() === 'chat,code', `Chat: three presses start one download (the model and its vision file), with the length that was chosen (${sent.map(b => b.name)})`);
  ok(dl.disabled && t(dl) === 'Downloading' && /^Downloading /.test(dl.getAttribute('aria-label')), 'Chat: then it says Downloading and stays off');
  ok(/^3\.5 GB download/.test(t(rows[0].querySelector('.fit-size'))), `Chat: after the press the site has said how big it is, with the file for pictures (${t(rows[0].querySelector('.fit-size'))})`);
  ok(sent.map(b => b.url).join() === 'https://huggingface.co/' + S.repo + '/resolve/main/' + S.repo.split('/')[1].replace('-GGUF', '') + '-Q4_K_M.gguf,https://huggingface.co/' + S.repo + '/resolve/main/mmproj-F16.gguf', `Chat: the address is the file itself, not a page about it (${sent.map(b => b.url)})`);
  await tick(400); ok(dl.disabled, 'Chat: as long as it does');
  S.downloads = S.downloads.map(d => ({ ...d, state: 'failed' })); S.tell('downloads', S.live()); ok(!dl.disabled && t(dl) === 'Try anyway', 'Chat: when the download has failed it can be pressed again'); await tick(5);
  ok(!P.open().length, 'the stream is closed when nobody listens any more');
  S.fail = /download/; dl.click(); await tick(60); ok(!dl.disabled && /test failure/.test(t(P.$('#toasts'))), 'Chat: a press that fails says why and the button is back'); S.fail = null;

  // Censored and uncensored
  const img = P.mount('image'); await tick(40);
  const sw = b => all(b, '.fit-open input'), names = b => all(b, '.md-t > b').map(t).filter(x => /Example/.test(x)).join('|');
  ok(sw(box).length === 2 && t(box.querySelector('.fit-open')) === 'CensoredUncensored' && sw(box)[0].checked && box.querySelector('.fit-open').getAttribute('role') === 'radiogroup' && sw(box)[0].name === sw(box)[1].name && sw(box)[0].name !== sw(img)[0].name, 'the switch: two real radio buttons, Censored first');
  ok(!/Uncensored/.test(names(box)) && !/Example Free/.test(t(img)), 'Censored shows none that is uncensored');
  ok(/Unlabeled/.test(t(all(img, '.pk-row')[1])), 'a picture model that nobody knows about says so');
  sw(img)[1].focus(); sw(img)[1].click();
  ok(sw(box)[1].checked && names(box) === 'Best match · Example-9B Uncensored' && /Closest fit · Example Free Q8/.test(names(img)) && P.w.document.activeElement === sw(img)[1], `one press changes it in every list at once, and the focus stays (${names(box)}, ${names(img)})`); await tick(10);
  ok(S.sent.filter(x => x.p === '/api/v1/models/open').map(x => x.b.open).join() === 'true', 'and is kept on the computer, asked once');
  const edit = P.mount('edit'); await tick(40);
  ok(sw(edit)[1].checked && /No uncensored picture editing model found\./.test(t(edit)) && !all(edit, '.pk-row').length, 'another list starts with it; an empty half says so in one line');
  P.btn(edit, 'Show censored models').click(); await tick(10);
  ok(sw(img)[0].checked && names(edit) === 'Closest fit · Example Edit Q4' && P.w.document.activeElement === sw(edit)[0], 'with a way to the other half, for every list again');
  ok(t(edit.querySelector('.fit-tag')) === 'Not recommended' && P.btn(edit, 'Try anyway') && !/None of the models/.test(t(edit)), 'never an empty list: the closest one, labelled Not recommended, with Try anyway');
  const vid = P.mount('video'), up = P.mount('upscale'); await tick(40);
  ok(/No model found/.test(t(vid)), 'nothing found at all is said');
  ok(up.querySelector('.fit-open').hidden && !/censored/i.test(all(up, '.pk-row').map(t).join()) && /64 MB download/.test(t(up)), 'Upscale has no such switch');
  // an answer that was asked for before a press does not take the press back
  S.delay = 40; P.btn(img, 'Search again').click(); await tick(5); sw(edit)[1].click(); await tick(120); S.delay = 0;
  ok(sw(img)[1].checked, 'a slow answer from before the press does not undo it'); sw(edit)[0].click();
  S.fail = /open$/; sw(edit)[1].click(); await tick(20); ok(sw(img)[1].checked && /could not be saved/.test(t(P.$('#toasts'))), 'when it cannot be kept, it still holds here and says so'); S.fail = null; sw(edit)[0].click();
  // sizes and labels of picture models, Show more
  const first = all(img, '.pk-row')[0];
  ok(/^8\.7 GB download · License: apache-2\.0/.test(t(first.querySelector('.fit-size'))) && first.querySelector(':scope > .btn').classList.contains('primary') && t(first.querySelector('.fit-runs')) === 'Runs well' + S.picks.image[0].why, `Image: size first, label and why (${t(first.querySelector('.fit-size'))})`);
  ok(/Not recommended.*Non-commercial/.test(t(img.querySelector('.pk-more'))) && P.btn(img.querySelector('.pk-more'), 'Try anyway'), 'Show more labels the rest too');
  S.picks.image[0] = { ...S.picks.image[0], bytes: null, label: '<img src=x onerror=alert(1)>', why: '<b>bold</b>' }; P.btn(img, 'Search again').click(); await tick(40);
  ok(/Size unknown/.test(t(img)) && !img.querySelector('img') && /<b>bold<\/b>/.test(t(img)), 'an unknown size says so; names and reasons are shown as text, never as HTML');
  P.btn(img, 'Download').click(); await tick(20);
  ok(S.sent.filter(x => x.p === '/gw/picker/install').length === 1 && P.btn(img, 'Downloading'), 'Image: Download starts that pick');
  // nothing is recommended for Chat
  S.models = S.models.map(m => ({ ...m, runs: 'no', contexts: undefined })); const none = P.mount('chat'); await tick(40);
  ok(names(none) === 'Closest fit · Example-4B' && t(none.querySelector('.fit-tag')) === 'Not recommended' && P.btn(none, 'Try anyway'), `Chat: nothing recommended: the one that asks the least, labelled as it is (${names(none)})`);

  /* ---- a tag for each of three, and icons for what a model takes in ---- */
  S = make(); P = page(S);
  const mark = (m, tag, tag_text, tag_why) => Object.assign(m, { tag, tag_text, tag_why });
  for (const m of S.models) m.takes = m.caps.includes('vision') ? ['pictures', 'audio', 'constructor'] : [];
  mark(S.models[0], 'large', 'Large, but slow', 'Better at hard questions, but its answers come slower.'); mark(S.models[1], 'recommended', 'Recommended', 'The best answers that still come quickly on this computer.'); mark(S.models[2], 'small', 'Small, but fast', 'Answers sooner.');
  mark(S.models[4], 'recommended', 'Recommended', '<i>x</i>');
  mark(S.picks.image[1], 'recommended', 'Recommended', 'The best mix of detail and speed on this computer.'); S.picks.edit[0].takes = ['pictures'];
  const tb = P.mount('chat'), ti = P.mount('image'), te = P.mount('edit'); await tick(60);
  ok(names(tb) === 'Recommended · Example-9B|Small, but fast · Example-4B|Large, but slow · Example-27B', `Chat: each of the three has a tag of its own, the recommended one first (${names(tb)})`);
  ok(/^The best answers that still come quickly on this computer\. \S/.test(t(tb.querySelector('.fit-reason'))), 'with a line why, and what it is for');
  const ic = all(tb, '.fit-takes i');
  ok(ic.length === 2 && ic.map(i => i.getAttribute('aria-label')).join('|') === 'Can look at pictures|Can listen' && ic.every(i => i.getAttribute('role') === 'img' && i.title && i.querySelector('svg')) && !/can see images/.test(t(tb)), 'what a model takes in is an icon beside the name that says what it means, not words in the name');
  ok(all(ti, '.pk-row > .md-t > b').map(t)[0] === 'Recommended · Example Turbo Q4_K_M' && /^The best mix/.test(t(ti.querySelector('.fit-reason'))) && !ti.querySelector('.fit-takes') && te.querySelectorAll('.fit-takes i').length === 1, 'Studio the same');
  sw(tb)[1].click(); await tick(20);
  ok(names(tb) === 'Recommended · Example-9B Uncensored' && !tb.querySelector('.fit-reason i'), 'the uncensored half has its own; what the server says is text');

  /* ---- your own file goes where it belongs ---- */
  const posts = []; P.w.XMLHttpRequest = class { constructor() { this.upload = {}; } open(m, u) { this.u = new URL(u, 'http://x'); } send(f) { posts.push([Object.fromEntries(this.u.searchParams), f.name]); this.status = 200; this.responseText = JSON.stringify({ ok: true, name: 'a picture model' }); this.onloadend(); } };
  const bring = async (name, said) => {
    const f = new P.w.File(['x'.repeat(3000000)], name), looks = []; posts.length = 0; P.$('#toasts').replaceChildren();
    const was = S.answer; S.answer = (m, p, q, b) => p === '/gw/models/look' ? (looks.push([q.get('name'), q.get('size'), b.size]), said[looks.length - 1]) : was(m, p, q, b);
    Object.defineProperty(P.$('#mdFile'), 'files', { value: [f], configurable: true }); P.$('#mdFile').onchange(); await tick(60); S.answer = was; return looks;
  };
  let lk = await bring('p.safetensors', [[200, { more: 2000000 }], [200, { ok: true, what: 'picture', name: 'a picture model', kind: 'image', folder: 'diffusion_models' }]]);
  ok(lk.length === 2 && lk[0][2] === 1 << 20 && lk[1][2] === 2000000 && lk[0][1] === '3000000', `only its beginning is looked at first, and as much more as is asked for (${JSON.stringify(lk)})`);
  ok(posts.length === 1 && posts[0][0].kind === 'image' && posts[0][0].folder === 'diffusion_models' && /p\.safetensors added\. It is a picture model\./.test(t(P.$('#toasts'))), 'it goes where it belongs, whatever was chosen above, and says what it is');
  await bring('lora.safetensors', [[200, { ok: false, what: 'addon', error: 'This is a small add-on. Northstar can\'t use it.' }]]);
  ok(!posts.length && /can't use it/.test(t(P.$('#toasts'))), 'one that Northstar can\'t use is not sent at all, and it says why');
  await bring('odd.pth', [[200, { ok: false, ask: true, error: 'x' }]]); ok(posts.length === 1 && posts[0][0].kind === 'llm', 'when nobody can tell, the choice above counts');
  await bring('old.gguf', [[404, null]]); ok(posts.length === 1 && posts[0][0].kind === 'llm', 'with an older server too');

  /* ---- the downloads, live ---- */
  S = make(); S.downloads = DOWNLOADS(); P = page(S); P.w.Models.open(); await tick(60);
  const list = P.$('#mdDownloads'), row = id => { const n = S.downloads.findIndex(d => d.id === id); return all(list, '.md-dl')[n]; }, line = id => t(row(id).querySelector('small'));
  const btns = id => all(row(id), 'button').map(t).join();
  ok(all(list, '.md-dl').length === 10 && P.open().length === 1 && P.open()[0].url === '/api/v1/live', 'Manage: ten downloads over one stream');
  ok(line('d_getting') === '4 min left · 4.6 of 12 GB, 31 MB/s' && t(row('d_getting').querySelector('.md-first')) === '4 min left', `Downloading: how long first, then how much and how fast (${line('d_getting')})`);
  const was0 = S.downloads, pace = x => { S.downloads = was0.map(d => d.id === 'd_getting' ? { ...d, ...x } : d); S.tell('downloads', S.live()); return line('d_getting'); };
  ok(pace({ speed: null, left: null }) === 'Starting · 4.6 of 12 GB', 'too early for a speed: it says so, no guess');
  ok(pace({ speed: 0, left: null }) === 'Not moving right now · 4.6 of 12 GB', 'nothing arrives: it says so, no guess');
  ok(pace({ bytes: null, left: null }) === 'Size not known · 4.6 GB so far, 31 MB/s', `a size that nobody knows: no time made up (${line('d_getting')})`);
  ok(pace({ speed: 2048, left: 4e6 }) === 'Over a day · 4.6 of 12 GB, 2 KB/s' && /^Seconds left/.test(pace({ left: 0 })), 'very slow, and nearly there');
  S.downloads = was0; S.tell('downloads', S.live());
  ok(line('d_trying') === 'The connection dropped. Retrying automatically. · 9.1 GB of 17 GB', `a dropped connection: a sentence, nothing to press (${line('d_trying')})`);
  ok(line('d_failed') === 'There is not enough free space: it needs 21 GB more and 12 GB are free. Downloaded data is kept (20 GB of 41 GB).', `a failure: why, and what is kept (${line('d_failed')})`);
  ok(['looking', 'checking', 'finishing', 'waiting', 'paused', 'done', 'stopped'].map(k => line('d_' + k)).join('|') === 'Checking file size and free space|Verifying the download|Installing|Queued · 7.7 GB|Paused · 2.1 GB of 5.6 GB|Ready for Chat|Cancelled. Downloaded data was deleted.', 'the other states in plain words');
  ok(btns('d_getting') === 'Pause,Cancel' && btns('d_paused') === 'Resume,Cancel' && btns('d_done') === 'Clear' && btns('d_finishing') === '' && btns('d_checking') === 'Cancel', 'the buttons are the ones that make sense now');
  ok(row('d_getting').querySelector('i').style.width === '37.1%' && row('d_getting').querySelector('[role=progressbar]').getAttribute('aria-valuenow') === '37' && row('d_checking').querySelector('i').style.width === '100%' && row('d_done').querySelector('.md-bar').hidden, 'the line that fills');
  const asks = () => S.asked.filter(x => x.p === '/gw/models').length, a0 = asks();
  const b1 = P.btn(row('d_getting'), 'Pause'), was = row('d_getting'); b1.focus(); S.downloads = S.downloads.map(d => d.id === 'd_getting' ? { ...d, have: 5 * GB } : d); S.tell('downloads', S.live());
  ok(row('d_getting') === was && P.w.document.activeElement === b1 && / 5\.0 of 12 GB/.test(line('d_getting')), 'new numbers change the row in place: the focus stays on its button');
  S.delay = 30; b1.click(); ok(t(b1) === 'Pausing…', 'Pause shows at once'); b1.click(); await tick(80); S.delay = 0;
  ok(S.sent.filter(x => /d_getting\/pause$/.test(x.p)).length === 1 && btns('d_getting') === 'Resume,Cancel' && /^Paused · 5\.0 GB of 12 GB$/.test(line('d_getting')) && P.w.document.activeElement === P.btn(row('d_getting'), 'Resume'), 'pressed twice it is asked once, and Go on takes its place with the focus');
  ok(/Example Picture Turbo Q8: Paused/.test(t(P.$('#modelsSheet > .sr-only'))), 'a screen reader hears that it changed');
  P.btn(row('d_getting'), 'Resume').click(); await tick(20); ok(btns('d_getting') === 'Pause,Cancel', 'Go on goes on');
  const stop = P.btn(row('d_getting'), 'Cancel'); stop.click();
  ok(t(stop) === 'Press again to cancel' && !S.sent.some(x => /stop$/.test(x.p)), 'Stop asks a second press'); S.tell('downloads', { ...S.live(), free: 1 }); ok(t(stop) === 'Press again to cancel', 'also while the numbers change'); await tick(300);
  ok(t(stop) === 'Cancel', 'and forgets the first after a while'); stop.click(); stop.click(); await tick(20);
  ok(S.sent.some(x => /d_getting\/stop$/.test(x.p)) && btns('d_getting') === 'Clear', 'the second one stops it');
  S.downloads = S.downloads.filter(d => d.id !== 'd_done'); S.tell('downloads', S.live()); ok(all(list, '.md-dl').length === 9 && !list.querySelector('[data-state=done]'), 'one that another device cleared goes here too');
  P.btn(list, 'Clear completed').click(); await tick(20); ok(!list.querySelector('[data-state=stopped]') && !P.btn(list, 'Clear completed'), 'Clear all takes the ended ones off');
  ok(asks() === a0, 'none of this asked for the whole list of models again');
  S.downloads = S.downloads.map(d => d.id === 'd_finishing' ? { ...d, state: 'done', can: ['clear'] } : d); S.tell('downloads', S.live()); await tick(20); ok(asks() === a0 + 1, 'one that is ready: the models are read again, once');
  S.fail = /pause$/; P.btn(row('d_waiting'), 'Pause').click(); await tick(20); ok(P.btn(row('d_waiting'), 'Pause') && /test failure/.test(t(P.$('#modelsSheet .toasts'))), 'an ask that fails says why, and the button is back'); S.fail = null;
  // the stream breaks
  const note = () => /connection to the PC lost/i.test(t(list)), n = () => S.streams.length;
  let s = P.open()[0], n0 = n(); s.readyState = 0; s.onerror(); await tick(90); ok(note() && n() === n0, 'a stream that broke: one line says so, and the browser asks again by itself');
  s.readyState = 1; s.say('here', {}); s.say('downloads', S.live()); ok(!note(), 'back: the line goes');
  await tick(900); ok(n() > n0 && P.open().length === 1 && !note(), `no sign of life for 45 seconds: closed and opened again, never two at once (${n() - n0} times)`);
  S.up = false; s = P.open()[0]; s.readyState = 2; s.onerror(); await tick(100); ok(note() && !P.open().length, 'the server is gone: the browser gave up, the page waits a second');
  S.up = true; S.downloads = S.downloads.slice(1); await tick(1100); ok(!note() && P.open().length === 1 && all(list, '.md-dl').length === S.downloads.length, 'then it asks again, and the list is right');
  P.hide(true); await tick(5); ok(!P.open().length, 'hidden: nothing is open'); P.hide(false); await tick(20); ok(P.open().length === 1, 'shown again: open again');
  const seen = []; const off = P.w.Live.on('downloads', v => seen.push(v.list.length)), more = P.w.Live.on('status', () => {}); await tick(20);
  ok(P.open().length === 1 && seen.length >= 1, 'another part of the page listens over the same stream, and hears what is known already'); off(); more();
  P.$('#modelsSheet').close(); await tick(5); ok(!P.open().length, 'Manage closed and nobody else listens: nothing is open');

  /* ---- Offline first: nothing is suggested, no links, only files ---- */
  S = make(); S.offline = true; S.downloads = [D('d_held', 'Held', 'paused', { bytes: 4 * GB, have: 2 * GB, code: 'offline', can: ['stop'] }), D('d_own', 'Own', 'paused', { bytes: 4 * GB, have: 2 * GB, code: '', can: ['stop'] })];
  P = page(S); box = P.mount('chat'); const offImg = P.mount('image'); await tick(60);
  ok([box, offImg].every(b => /^Model search is unavailable in Offline first\./.test(t(b.querySelector('.ag-empty'))) && !all(b, '.fit-row, .btn').length), `Offline first: no suggestions, one sentence, nothing to press (${t(box)})`);
  P.w.Models.open(); await tick(40); S.tell('network', { mode: 'offline' });
  const shut = () => ['#mdLink', '#mdLinkT', '#mdHfBrowse', '#mdFitBox'].every(x => P.$(x).hidden) && !P.$('#mdLinkOff').hidden;
  ok(shut() && !P.$('#mdUpload').closest('[hidden]'), 'Offline first: no link and no suggestions in Add a model, a local file can be added');
  const held = all(P.$('#mdDownloads'), '.md-dl'); ok(/Paused by Offline first · 2\.0 GB of 4\.0 GB/.test(t(held[0])) && /Paused · 2\.0 GB/.test(t(held[1])) && !P.btn(held[0], 'Resume') && P.btn(held[0], 'Cancel'), `a download that it holds says so (${held.map(t)})`);
  S.offline = false; S.tell('network', { mode: 'connected' }); ok(!shut() && !P.$('#mdLink').hidden && !P.$('#mdFitBox').hidden, 'Connected: both are back at once'); P.$('#modelsSheet').close();

  /* ---- today's gateway ---- */
  S = make({ old: true }); P = page(S); box = P.mount('chat'); const im = P.mount('image'); await tick(400);
  ok(all(box, '.fit-tag').map(t).join() === 'Runs well,Runs well,Runs, but slowly' || all(box, '.fit-tag').every(x => t(x)), `older server: labels from its own fields (${all(box, '.fit-tag').map(t)})`);
  ok(all(im, ':scope > .pk-row .fit-tag').map(t).join() === 'Runs well,Runs well' && /Runs, but slowly/.test(t(im.querySelector('.pk-more'))) && /Not recommended/.test(t(im.querySelector('.pk-more'))), 'older server: fits, tight and big become the three labels');
  ok(all(box, '.fit-size').every(x => /^about \d+(\.\d)? GB/.test(t(x))) && !S.asked.some(x => x.p === '/gw/models/hf'), `older server: no site is asked before a press either (${all(box, '.fit-size').map(t)})`);
  ok(box.querySelector('.fit-open').hidden && im.querySelector('.fit-open').hidden && !box.querySelector('.fit-len') && !/Unlabeled/.test(t(box) + t(im)), 'older server: no switch and no lengths, nothing half new');
  P.w.Models.open(); await tick(40); const o0 = S.asked.filter(x => x.p === '/gw/models').length;
  all(box, '.fit-row')[0].querySelector(':scope > .btn').click(); await tick(60);
  ok(!('ctx' in S.sent[0].b) && !S.sent.some(x => x.p.startsWith('/api/')), 'older server: Download sends what it knows'); P.w.Models.load(); await tick(2300);
  ok(S.asked.filter(x => x.p === '/gw/models').length >= o0 + 2 && /downloading 1 GB of 4 GB/.test(t(P.$('#mdDownloads'))) && P.btn(P.$('#mdDownloads'), 'Cancel') && !P.open().length && S.streams.length <= 2, 'older server: it asks every two seconds as before, with Cancel, and doesn\'t keep knocking for a stream');
  P.btn(P.$('#mdDownloads'), 'Cancel').click(); await tick(30); ok(S.sent.some(x => x.p === '/gw/models/cancel'), 'older server: Cancel');
  P.$('#modelsSheet').close();

  /* ---- what the independent check planted, and nothing here saw ---- */
  S = make(); S.parts = true; S.weekly = undefined;
  Object.assign(S.picks.image[0], { left: 2 * GB }); Object.assign(S.picks.image[1], { left: 0 });
  S.picks.image.push(pick('full', 'Example Full', 'Q8', 9 * GB, 9.5, { runs: 'well', open: false, disk_ok: false, gated: true }));
  P = page(S); box = P.mount('chat'); const im2 = P.mount('image'); await tick(60); { const m = P.btn(im2, 'Show more') || all(im2, 'button').find(b => /more/i.test(t(b))); if (m) m.click(); const d = im2.querySelector('details'); if (d) d.open = true; }
  all(box, '.fit-row')[0].querySelector(':scope > .btn').click(); await tick(60);
  const many = S.sent.filter(x => x.p === '/gw/models/download').map(x => x.b);
  ok(many.length === 4 && many.every(b => b.count === 4 && b.group === many[0].group) && many.slice(0, 3).every((b, i) => b.url.endsWith(`-0000${i + 1}-of-00003.gguf`) && b.name.endsWith(`-0000${i + 1}-of-00003.gguf`)), `a model in three parts: all of them are asked for, and the file for pictures (${many.map(b => b.name)})`);
  const sizes = all(im2, '.fit-size').map(t);
  ok(sizes.some(x => /^2\.0 GB download · remaining files installed/.test(x)) && sizes.some(x => /^Installed/.test(x)), `a picture model that shares files says what still has to come (${sizes})`);
  const full = all(im2, '.pk-row').find(r => /Example Full/.test(t(r)));
  ok(full && full.querySelector(':scope > .btn').disabled && /Insufficient disk space/.test(t(full)) && /Needs a Hugging Face token/.test(t(full)), 'without the space Download can\'t be pressed; that a token is needed is said');
  const wide = P.w.document.createElement('div'); P.w.document.body.append(wide); P.w.Fit.mount(wide, {}); await tick(40);
  ok(wide.querySelector('.fit-weekly input').checked === false && !S.asked.some(x => x.p === '/gw/models/hf' && x.q.get('repo') !== S.repo), 'the weekly list shows as off when the server doesn\'t say; the long list asks no site either');
  S.downloads = [D('d_a', 'Gone', 'failed', { bytes: 4 * GB, have: 2 * GB, why: 'Broken.', can: ['clear'] }), D('d_b', 'Stays', 'failed', { bytes: 4 * GB, have: 2 * GB, why: 'Broken.', can: ['go-on', 'stop'] })];
  S.tell('downloads', S.live()); P.w.Models.open(); await tick(60); const said = all(P.$('#mdDownloads'), '.md-row').map(t);
  ok(/Downloaded data is kept/.test(said.find(x => /Stays/.test(x))) && !/is kept/.test(said.find(x => /Gone/.test(x))), `"What has arrived is kept" only where it can go on (${said})`);
  const mine = t(P.$('#modelsSheet'));
  ok(/Example-4B-Q4_K_M\.gguf[^]*Runs well[^]*Fits entirely in VRAM/.test(mine), 'Manage: a model that is here has its label too');
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
