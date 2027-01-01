// The Video tab follows the video model's own settings (models.json profile "video", set by its pick in gw\picker.ps1,
// passed as UI.video by /gw/ui.js): frames a second, which inputs it takes, and its Quality buttons.
// Fake gateway, no desktop, no GPU. Desktop and phone.   node tests\video_tab_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks: with no settings it is as before (24 fps, 49/73/121 frames, 480p and 720p, an optional starting image); a 16 fps
// prompt-only 480p model gets 33/49/81 frames, one Quality button, no starting image; a model that always starts from an
// image keeps Generate off until one is chosen.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'http://northstar.test';
const BASE = { labels: { fast: 'Test Fast', video: 'Test Video' }, picker: [['fast', 'Fast', '']], steps: { fast: [4, 12, 8, ''] },
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'image', ready: true, profile: 'video', profile_label: 'Test Video', image: 'ready', llm: false, code: false,
  chat_model: '', code_model: '', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, answering: 0, clip: null, parked: false, running: [],
  installed: { fast: true, edit: true, video: true, upscale: true, voice: true, music: true, code: true, clip: true } };

function gateway(UI, sent) {
  return async route => {
    const r = route.request(), u = new URL(r.url()), p = u.pathname, m = r.method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) {
      const f = path.join(WEB, file);
      if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
      return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json(STATUS);
    if (p === '/sdcpp/v1/vid_gen') { sent.push(JSON.parse(r.postData() || '{}')); return json({ id: 'v' + sent.length, status: 'queued' }, 202); }
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/code/projects') return json({ projects: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  for (const [sz, dev] of [['desktop', { viewport: { width: 1440, height: 900 } }], ['phone', devices['iPhone 13']]]) {
    async function open(video) {
      const sent = [], ctx = await browser.newContext(dev), errs = [];
      await ctx.route('**/*', gateway(Object.assign({}, BASE, video ? { video } : {}), sent));
      const page = await require('./arrive')(ctx.newPage()); page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
      await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1200);
      await page.click('#modes [data-mode="video"]'); await page.waitForTimeout(300);
      await page.fill('#vidPrompt', 'a fox in the snow'); await page.waitForTimeout(200);
      const segs = sel => page.locator(sel + ' button').allTextContents();
      const generate = async len => { await page.locator('#vidLengths button', { hasText: len }).click(); await page.click('#goBtn'); await page.waitForTimeout(500); return sent[sent.length - 1]; };
      return { ctx, page, sent, errs, segs, generate, srcShown: () => page.isVisible('.src[data-src="video"]'), go: () => page.evaluate(() => [document.querySelector('#goBtn').disabled, document.querySelector('#goLabel').textContent]) };
    }
    // No settings: as before.
    let t = await open(null);
    check((await t.segs('#vidRes')).join() === '480p,720p' && await t.srcShown(), `${sz}: no video settings: 480p and 720p, and a starting image is optional`);
    let b = await t.generate('2s'), b5 = await t.generate('5s');
    check(b && b.fps === 24 && b.video_frames === 49 && b5.video_frames === 121 && b.width === 832 && b.height === 480 && !b.init_image, `${sz}: 24 fps, 49 frames for 2 s and 121 for 5 s, 832 × 480 (${b && b.fps}, ${b && b.video_frames}, ${b5 && b5.video_frames})`);
    check(!t.errs.length, `${sz}: no script errors${t.errs.length ? ': ' + t.errs.join(' | ') : ''}`); await t.ctx.close();
    // A 16 fps model that takes a prompt only, 480p only (Wan 2.1 T2V 1.3B's pick).
    t = await open({ fps: 16, inputs: 'text', res: ['480'] });
    check((await t.segs('#vidRes')).join() === '480p' && !(await t.srcShown()), `${sz}: a prompt-only 480p model: one Quality button, no starting image`);
    check(/· 33 frames/.test(await t.page.textContent('#vidDims')), `${sz}: the size line counts frames at its 16 fps (${await t.page.textContent('#vidDims')})`);
    b = await t.generate('2s'); b5 = await t.generate('5s');
    check(b && b.fps === 16 && b.video_frames === 33 && b5.video_frames === 81 && !b.init_image, `${sz}: 16 fps, 33 frames for 2 s and 81 for 5 s (${b && b.fps}, ${b && b.video_frames}, ${b5 && b5.video_frames})`);
    check(!t.errs.length, `${sz}: no script errors${t.errs.length ? ': ' + t.errs.join(' | ') : ''}`); await t.ctx.close();
    // A model that always starts from an image (Wan 2.2 I2V A14B's pick).
    t = await open({ fps: 16, inputs: 'image', res: ['480', '704'] });
    const [off, label] = await t.go();
    check(await t.srcShown() && off && /Choose an image to start from/.test(label) && /needed/.test(await t.page.textContent('.field:has(.src[data-src="video"]) .label')), `${sz}: an image-only model: Generate stays off until you choose a starting image ("${label}")`);
    await t.page.click('#goBtn', { force: true }).catch(() => {}); await t.page.waitForTimeout(300);
    check(!t.sent.length, `${sz}: and nothing is sent without one`);
    check(!t.errs.length, `${sz}: no script errors${t.errs.length ? ': ' + t.errs.join(' | ') : ''}`); await t.ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
