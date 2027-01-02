// Studio on the engine room's waiting list (the status says "queue": true): Generate sends at once whatever is loaded, nothing
// is dropped, a lost connection never makes something twice or forgets a job, and each waiting one has Run now and an X.
// Fake gateway with a list, no desktop:   node tests\queue_e2e.js   CHROMIUM=<file> for another browser   SHOTS=1 -> tests\shots\queue-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };

// G.line: what waits, in order. G.st: what is laid over the status. G.lose: how many asks get lost on the way back. G.down: no answer at all.
function gateway(G) {
  return async route => {
    const r = route.request(), p = new URL(r.url()).pathname, m = r.method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file && fs.existsSync(path.join(WEB, file))) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (G.down) return route.abort();
    if (p === '/gw/status') return json({ engine: 'llm', ready: true, profile: null, image: 'off', llm: true, chat_model: 'Test Chat', busy: G.line.length, pending: 0, tasks: 0, saved: 0, switching: null, queue: true, wish: null, holds: [], parked: false,
      answering: 1, running: G.line.map(j => ({ id: j.id, kind: j.kind, state: 'waiting', title: j.title })), installed: { music: true, edit: true, image: true, video: true, voice: true, fast: true, chat: true, clip: true }, ...G.st });
    if (p === '/gw/use') { const b = JSON.parse(r.postData()); G.uses.push(b); if (b.cancel) return json({ ok: true }); return G.use ? json(...G.use(b)) : json({ ok: true, switching: true }, 202); }
    const kind = { '/sdcpp/v1/img_gen': 'img_gen', '/gw/voice/tts': 'voice', '/gw/music': 'music' }[p];
    if (kind && m === 'POST') {
      const id = r.headers()['x-northstar-ask'], b = JSON.parse(r.postData());
      G.asks.push({ kind, id, meta: JSON.parse(r.headers()['x-northstar-meta'] || '{}') });
      if (!G.line.some(j => j.id === id)) G.line.push({ id, kind, title: b.prompt || b.text });
      if (G.lose-- > 0) return route.abort();
      return json(kind === 'img_gen' ? { id, status: 'queued' } : { task: id }, 202);
    }
    const at = id => G.line.findIndex(j => j.id === id), id = p.split('/').at(-1);
    if (p.startsWith('/sdcpp/v1/jobs/') && m === 'GET') return G.odd ? json({ error: 'odd' }, 500) : json({ id, status: 'queued', state: 'waiting', queue_position: at(id), progress: null });
    if (p.startsWith('/gw/task/') && m === 'GET') return json({ id, status: 'running', stage: 'waiting', queue_position: at(id) });
    const now = p.match(/^\/api\/v1\/jobs\/(\w+)\/now$/);
    if (now) { const [j] = G.line.splice(at(now[1]), 1); G.line.unshift(j); G.did.push('now ' + j.kind); return json({ ok: true }); }
    if (p === '/gw/task/cancel') { const [j] = G.line.splice(at(JSON.parse(r.postData()).task), 1); G.did.push('stop ' + j.kind); return json({ ok: true, status: 'cancelled' }); }
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (p.startsWith('/gw/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  let fails = 0, runs = 0;
  await Promise.all([['phone', { ...devices['iPhone 13'] }], ['desktop', { viewport: { width: 1440, height: 900 } }]].map(async ([sz, dev]) => {
    const ok = (name, c, got) => { runs++; if (!c) fails++; console.log(`${c ? 'ok  ' : 'FAIL'} ${sz}: ${name}${c || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); };
    const G = { line: [], st: {}, asks: [], uses: [], did: [], lose: 0, down: false };
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', reducedMotion: 'reduce' }); await ctx.route('**/*', gateway(G));
    const page = await require('./arrive')(ctx.newPage()), errs = []; page.on('pageerror', e => errs.push(String(e).slice(0, 200))); page.setDefaultTimeout(8000);
    const until = async (f, a) => page.waitForFunction(f, a, { timeout: 9000 }).then(() => true, () => false);
    await page.goto('http://northstar.test/#studio', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1200);
    const came = async f => { for (let n = 0; n < 40 && !f(); n++) await page.waitForTimeout(100); return f(); };
    const go = async (mode, box, text) => { await page.click(`#modes button[data-mode="${mode}"]`); await page.waitForTimeout(150); await page.fill(box, text); await page.click('#goBtn'); await page.waitForTimeout(500); };

    await go('image', '#imgPrompt', 'a made up hill');
    ok('Generate sends at once with Chat loaded, and asks for no model first', G.asks.length === 1 && !G.uses.length && G.line.length === 1, G.asks);
    ok('it names the model and itself', G.asks[0].meta.profile === 'fast' && /^j_[a-z0-9]{20}$/.test(G.asks[0].id), G.asks[0]);
    ok('it says what it waits for', await until(() => /In line.*after the answer being written/.test(document.querySelector('#hudText').textContent)), await page.textContent('#hudText'));
    ok('no notice covers Studio', !(await page.$eval('#sleep', e => e.classList.contains('on'))));
    G.lose = 2;
    await go('voice', '#voiceText', 'Hello there.');
    ok('an ask whose answer got lost is sent again under the same name', await until(() => S.tasks.size === 1) && await came(() => G.asks.length === 4) && new Set(G.asks.slice(1).map(a => a.id)).size === 1 && G.line.length === 2, G.asks);
    ok('the first job is still there (review problem 20)', await page.evaluate(() => S.jobs.size) === 1);
    ok('the second one shows with Run now and an X', await until(() => [...document.querySelectorAll('.qitem')].some(q => /Speaking: Hello/.test(q.textContent) && q.querySelectorAll('button').length === 2)), await page.textContent('#queue'));
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `queue-${sz}.png`) });
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    ok('nothing sticks out sideways', wide <= 0, wide);
    await page.click('.qitem:has-text("Speaking") button.now');
    ok('Run now puts it first', await until(() => { const a = S.tasks.get(S.activeId); return a && a.kind === 'voice'; }) && G.did[0] === 'now voice', G.did);
    await page.evaluate(() => { S.st.parked = true; });
    await page.click('.qitem:has-text("a made up hill") button.now');
    ok('and so for the picture', await until(() => S.jobs.has(S.activeId)) && G.did[1] === 'now img_gen', G.did);
    await page.click('.qitem:has-text("Speaking") button[aria-label]');
    ok('the X takes it off the list on the computer', await until(() => true) && G.did[2] === 'stop voice', G.did);
    await page.evaluate(() => S.tasks.clear());

    // The connection is down for long: the page waits (73).
    G.down = true;
    await page.evaluate(() => { for (const j of S.jobs.values()) j.errors = 25; });
    await page.waitForTimeout(3500);
    ok('no answer for long: the job stays', await page.evaluate(() => S.jobs.size) === 1);
    G.down = false; G.odd = true;
    await page.waitForTimeout(3500);
    ok('given up on, it is picked up again from the list', await until(() => S.jobs.size === 1 && [...S.jobs.values()][0].errors < 25));
    G.odd = false;

    // What still needs its model ready first (Clip): its turn was taken by something else, so it says so instead of starting much later (21).
    G.st = { engine: 'image', profile: 'fast', ready: true, llm: false, answering: 0 };
    await page.evaluate(async () => { await refreshStatus(); ensure({ engine: 'llm', profile: null }, 'your Chat model', () => {}, 'clip'); });
    ok('one that lost its turn asks again, as the same page and not as a new press', await came(() => G.uses.length > 1) && G.uses[1].again && !G.uses[0].again && !!G.uses[0].page && G.uses[0].page === G.uses[1].page, G.uses);
    G.use = () => [{ error: 'The graphics card is kept free until you ask again.' }, 400];
    ok('and says what became of it', await until(() => S.pending && /kept free/.test(S.pending.error || '')), await page.evaluate(() => S.pending));
    G.use = null;
    G.st = { engine: 'image', ready: true, profile: 'fast', wish: { engine: 'llm', profile: null } };
    await page.evaluate(async () => { S.pending = null; await refreshStatus(); ensure({ engine: 'llm', profile: null }, 'your Chat model', () => {}, 'clip'); });
    await page.waitForTimeout(5500);
    ok('one that is still in line does not', await page.evaluate(() => !!S.pending && !S.pending.error));
    await page.evaluate(() => { S.pending = null; renderEngine(); });

    // A clip can't be put back into the line: Run now asks first, and the notice says that it is lost.
    G.line = [{ id: 'j_aaaaaaaaaaaaaaaaaaa1', kind: 'img_gen', title: 'one' }, { id: 'j_aaaaaaaaaaaaaaaaaaa2', kind: 'img_gen', title: 'two' }]; G.did = [];
    G.st = { engine: 'llm', holds: ['clip'], answering: 0 };
    await page.evaluate(() => refreshStatus());
    const said = []; let yes = false; page.on('dialog', d => { said.push(d.message()); return yes ? d.accept() : d.dismiss(); });
    await page.click('.qitem button.now'); await page.waitForTimeout(300);
    ok('Run now asks before it stops a clip for good', said.length === 1 && /stops the clips being made for good/.test(said[0]) && !G.did.length, { said, did: G.did });
    yes = true; await page.click('.qitem button.now');
    ok('and does it on a yes', await came(() => G.did.length === 1), G.did);
    G.st.holds = []; await page.evaluate(() => refreshStatus()); await page.click('.qitem button.now'); await page.waitForTimeout(300);
    ok('no question when nothing is lost', said.length === 2 && G.did.length === 2, { said, did: G.did });
    const same = await page.evaluate(async () => { const b = document.querySelector('.qitem button.now'); await new Promise(r => setTimeout(r, 3000)); return b === document.querySelector('.qitem button.now'); });
    ok('a button stays the same one while nothing changes, so no press gets lost', same);

    // What waits uses nothing.
    G.st = { engine: 'off', llm: false, ready: false, parked: true, waiting: 2, answering: 0 };
    await page.evaluate(() => refreshStatus());
    const cost = await page.evaluate(() => [document.querySelector('#costLiveHead').textContent, document.querySelector('#costLiveSub').textContent]);
    ok('the cost window tells a paused line from work', /nothing loaded/.test(cost[0]) && /2 in line, paused/.test(cost[1]), cost);

    // A model's name may have any letter. A header carries only plain ones.
    G.asks = []; await page.evaluate(() => api.submit('img_gen', { prompt: 'x' }, { profile: 'fast', model: 'Mod\u00e8le \u00b7 \u901a' }));
    ok('a model name with other letters arrives whole', G.asks[0] && G.asks[0].meta.model === 'Mod\u00e8le \u00b7 \u901a', G.asks[0]);

    // Chat waits its turn, says for what, and goes on by itself. A model that fails at once says why.
    const bar = () => page.evaluate(() => { const b = [...document.querySelectorAll('.loadbar')].find(b => !b.hidden); return b ? b.dataset.state + ': ' + b.innerText.replace(/\s+/g, ' ') : ''; });
    const shows = async w => { for (let n = 0; n < 80 && !w.test(await bar()); n++) await page.waitForTimeout(100); return w.test(await bar()); };
    G.st = { engine: 'image', profile: 'fast', ready: true, llm: false, answering: 0, waiting: 0, running: [{ id: 'other', kind: 'vid_gen', state: 'running', title: 'x' }], busy: 1 }; G.line = []; G.uses = [];
    G.use = b => b.force ? [{ ok: true, switching: true }, 202] : [{ error: 'media-busy' }, 409];
    await page.evaluate(() => { S.jobs.clear(); S.tasks.clear(); S.seen.add('other'); goView('chat'); }); await page.evaluate(() => refreshStatus());
    await page.fill('#chatInput', 'and then?'); await page.click('#sendBtn');
    ok('Chat says what it waits for', await shows(/^wait: A video is still being made\. .* loads after that, and your message goes out then\./), await bar());
    ok('and asks again by itself, never with force', (await came(() => G.uses.length > 2) || await came(() => G.uses.length > 2)) && G.uses.every(u => !u.force) && !G.uses[0].again && G.uses.slice(1).every(u => u.again), G.uses);
    await page.click('.loadbar:not([hidden]) .lb-no'); await page.waitForTimeout(300);
    const n = G.uses.length; await page.waitForTimeout(3200);
    ok("Don't send takes the wish back", G.uses.at(-1).cancel === true && G.uses.length === n && await page.inputValue('#chatInput') === 'and then?', G.uses.slice(-2));
    G.use = () => { G.st = { engine: 'off', ready: false, llm: false, answering: 0, running: [], busy: 0, switching: { engine: 'llm', profile: null, stage: 'error', elapsed: 0, error: 'this model is newer than the engine that runs it' } }; return [{ ok: true, switching: true }, 202]; };
    await page.click('#sendBtn');
    ok('a model that is refused at once: the reason, not "Loading" for ever', await shows(/^error: Couldn't load .*newer than the engine/), await bar());
    ok('and it is not loaded again for that', await page.waitForTimeout(3500).then(() => G.uses.length) === n + 1, G.uses.slice(n));
    await page.evaluate(() => Chat.unqueue());
    G.use = null; G.st = {}; await page.evaluate(() => { V.load = null; goView('studio'); }); await page.evaluate(() => refreshStatus());
    await page.evaluate(() => { S.pending = null; renderEngine(); });

    // An engine that is still being installed: a song waits in the line for it, Chat asks again by itself, and one that was left out offers itself.
    const part = (key, label, state) => ({ parts: [{ key, label, state, text: 'ACE-Step', done: 1e9, total: 4e9, error: '', again: 'page' }], ready: 1 });
    G.line = [{ id: 'j_aaaaaaaaaaaaaaaaaaa3', kind: 'music', title: 'calm' }]; G.st = { answering: 0, install: part('music', 'Music', 'running') };
    await page.evaluate(() => { S.jobs.clear(); S.tasks.clear(); return refreshStatus().then(() => addTask('j_aaaaaaaaaaaaaaaaaaa3', 'music', 'Composing', 'calm')); });
    ok('a song in line says which engine it waits for', await until(() => /In line.*until Music is installed/.test(document.querySelector('#hudText').textContent)), await page.textContent('#hudText'));
    G.line = []; G.uses = []; G.st = { engine: 'off', ready: false, llm: false, answering: 0, running: [], busy: 0, install: part('llm', 'Chat', 'running') };
    G.use = () => [{ error: 'installing', part: 'llm' }, 409];
    await page.evaluate(() => { S.tasks.clear(); goView('chat'); }); await page.evaluate(() => refreshStatus());
    await page.fill('#chatInput', 'and now?'); await page.click('#sendBtn');
    ok('Chat shows how far its engine is', await shows(/Chat is being installed: ACE-Step .* \(25%\)\. Your message goes out when it is ready/), await bar());
    ok('and asks again until it is in', (await came(() => G.uses.length > 1) || await came(() => G.uses.length > 1)) && G.uses.slice(1).every(u => u.again && !u.force), G.uses);
    G.st = { ...G.st, install: null, installed: { llm: false } }; const asked = await page.evaluate(() => refreshStatus()).then(() => G.uses.length);
    ok('Chat that was left out offers to be added', await shows(/Add it/), await bar());
    await page.waitForTimeout(3200); ok('and nothing is asked for meanwhile', G.uses.length <= asked + 1, G.uses.length - asked);
    G.use = null; G.st = {}; await page.evaluate(() => { V.load = null; Chat.unqueue(); goView('studio'); }); await page.evaluate(() => refreshStatus());

    G.st = {}; await page.evaluate(() => { S.gallery = [{ id: '1', job: 'a', kind: 'voice', ms: 6e4, prompt: 'hello' }]; goView('studio'); }); await page.click('#modes button[data-mode="voice"]'); await page.fill('#voiceText', 'a text of some length'); await page.waitForTimeout(200);
    ok('Generate names no time: nothing is measured yet', !/≈|\d ?s\b|\bmin|compute/.test(await page.textContent('#goBtn')), await page.textContent('#goBtn'));
    const hud = await page.evaluate(() => { const w = { id: 'x', kind: 'img_gen', mode: 'image', status: 'generating', body: { prompt: 'p', width: 64, height: 64, seed: 1, sample_params: { sample_steps: 20 } }, progress: { stage: 'sampling', completed: 5, total: 20 } }, t = () => document.querySelector('#hudText').textContent, r = [];
      for (const left of [undefined, null, 40, 130]) { w.left = left; showProgress(w); r.push(t()); }
      for (const [kind, label, stage] of [['music', 'Composing', 'composing'], ['upscale', 'Upscaling', 'upscaling'], ['voice', 'Speaking', 'waiting']]) { const k = { id: 'y', kind, label, title: 'hello', stage, t0: Date.now() - 3e4 }; S.tasks.set('y', k); showProgress(k); r.push(document.querySelector('#bar').classList.contains('any')); S.tasks.delete('y'); }
      showProgress(w); r.push(document.querySelector('#bar').classList.contains('any')); hideProgress(); return r; });
    ok('a picture says a time only when it was measured', hud[0] === hud[1] && !/remaining/.test(hud[0]) && /step 6 of 20 · under a minute for the remaining steps/.test(hud[2]) && /about 2 min for the remaining steps/.test(hud[3]), hud);
    ok('the bar of a song and of an upscale claims no share that is done', hud[4] && hud[5] && !hud[6] && !hud[7], hud);
    ok('no script errors', !errs.length, errs);
    await ctx.close();
  }));
  await browser.close(); console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
