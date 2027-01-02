// Northstar page: the space you enter. One star field with real depth, one camera, and the north star far ahead at the center.
// While Northstar loads you glide towards the star: how near it is, is the real progress. When everything is in, the star
// flashes once and goes back into the distance, and the page comes from where it went. At rest nothing is drawn.
// Plain 2D canvas, no libraries. `Space` draws and knows nothing of the page; `Entrance`, below it, ties it to this page.
// Two canvases: `canvas` has the stars, sharp. `haze`, under it, has the wide soft lights at a fifth of the size, because
// a soft light looks the same there and costs a twenty-fifth.
// Runs before every other script (index.html). Map: AGENTS.md "Code map". Test: tests\page_start_e2e.js.
//
//   const space = Space(canvas, haze, { color, on }); on(event): 'arrive' = the page may come in now, 'rest' = everything has settled
//   space.open({ motion, kind })                     motion: full | calm | off
//   space.progress(p)                                p 0 to 1, only ever the real progress. While it is not known, call nothing: you glide on, the star waits
//   space.ready()  space.fail()  space.retry()  space.skip()
//   space.look(x, { now, up })                       move to section x: sideways, or up and down when the sections stand in a column (up). now = without moving: where you are is x's place
//   space.bright(v)                                  .5 to 1: how bright the sky is once the page is there
'use strict';
const Space = (canvas, haze, { color, on = () => {} }) => {
  const ctx = canvas.getContext('2d'), far = haze.getContext('2d'), SMALL = 5;
  const TAU = Math.PI * 2;
  const clamp = (v, a = 0, b = 1) => v < a ? a : v > b ? b : v;
  const mix = (a, b, t) => a + (b - a) * t;
  const soft = (a, b, v) => { v = clamp((v - a) / (b - a)); return v * v * (3 - 2 * v); };
  const glide = t => .5 - Math.cos(Math.PI * clamp(t)) / 2;                       // slow, faster, slow
  const near = (v, to, dt, ms) => to + (v - to) * Math.exp(-dt / ms);
  const seeded = s => () => { s = s + 0x6D2B79F5 | 0; let t = Math.imul(s ^ s >>> 15, 1 | s); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };

  /* ---------------- timings, in milliseconds ---------------- */
  // One entrance for every load, and nothing guesses how long that takes. first: the least you see of the space. reach: the last stretch to the star, from
  // wherever you are: a little longer from far away. up and top: the flash, a sharp start and a moment to see it. fall: its rays go out while the star
  // already leaves. From the flash on every opening takes the same time.
  const T = { first: 120, reach: [340, 480], up: 100, top: 540, fall: 210, away: 1150, pageComes: 520, quick: 300, calm: 460 };
  const FLASH = 1.25;                                                             // how much bigger the star gets, at most

  /* ---------------- the north star's own shape (24 by 24 box, middle at 12,11) ---------------- */
  const SHAPE = [[0, -9.5], [2.1, -2.1], [9.5, 0], [2.1, 2.1], [0, 9.5], [-2.1, 2.1], [-9.5, 0], [-2.1, -2.1]].map(([x, y]) => [x / 9.5, y / 9.5]);
  const FULL = 28;                                                                // its arm in pixels when you have reached it: the 72 px star of today
  const POINT = { r: 1.3, white: 1, light: .55, a: .62, ray: 0 };                 // where it stays: a small, steady star far ahead

  /* ---------------- the sky: three depths ---------------- */
  const rnd = seeded(20261231), bell = () => (rnd() + rnd() + rnd()) / 1.5 - 1;
  // Near and middle: you pass these. Few are bright, most are faint.
  const STARS = Array.from({ length: 3000 }, () => ({ x: rnd() * 2, y: rnd() * 2 - 1, z: rnd(), m: .26 + .74 * rnd() ** 2.6, c: rnd() < .2 ? 1 : rnd() < .2 ? 2 : 0 }));
  // So far away that they never come closer: the band of a galaxy across the sky. Against it you see that the others move.
  const BAND = Array.from({ length: 1100 }, () => { const t = rnd() * 2.6 - 1.3, d = bell() * .3 * (1 - .35 * Math.abs(t)); return { x: t, y: -.42 * t + d, a: mix(.16, .62, rnd() ** 2) * (1 - Math.abs(d) * 1.5), s: rnd() < .14 ? 1.5 : 1 }; });
  const GLOW = [[-.9, .4, .55, 2], [-.35, .1, .62, 1], [.2, -.06, .7, 1], [.72, -.34, .6, 2]].map(([x, y, r, c]) => ({ x, y, r, c }));
  // A few very large, very faint clouds between the stars, which you also pass.
  const CLOUDS = [[.2, -.3, .3, .8, 1], [1.7, .4, .55, .95, 2], [.95, .55, .8, 1.05, 1], [1.3, -.5, .95, 1.1, 2], [.6, .05, .62, .75, 2]].map(([x, y, z, r, c]) => ({ x, y, z, r, c }));

  let w = 0, h = 0, cx = 0, cy = 0, S = 1, scale = 1, paint = null, motion = 'full';
  let phase = 'rest', at = 0, age = 0, target = 0, shown = 0, start = 0, pace = 0, isReady = false, hurry = false, told = true, stopped = false, off = T.quick;
  let flow = 1, float = 0, skyA = 0;                                              // flow: 1 gliding, 0 standing still after a failure. float: how much you drift from side to side
  const cam = { x: 0, y: 0, z: 0, vx: 0, vy: 0, vz: 0, toX: 0, toY: 0 }; let place = null, back = .62;   // place: the section you are at. back: how bright the sky is behind the page
  let star = { ...POINT }, from = star, timer = 0, last = 0;
  const stats = { frames: 0, gaps: [], draw: 0, drawn: 0 };

  /* ---------------- colors and lights ---------------- */
  const hex = s => [1, 3, 5].map(i => parseInt(s.slice(i, i + 2), 16));
  const blend = (a, b, t) => a.map((v, i) => Math.round(mix(v, b[i], t)));
  const css = (c, a = 1) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;
  const sheet = (x, y) => { const k = document.createElement('canvas'); k.width = x; k.height = y; return [k, k.getContext('2d')]; };
  function lamp(c, size, fall) {                                                  // a round light that fades like real light does
    const [k, g] = sheet(size, size), m = size / 2, r = g.createRadialGradient(m, m, 0, m, m, m);
    for (let i = 0; i <= 16; i++) { const d = i / 16; r.addColorStop(d, css(c, (Math.exp(-d * d * fall) * (1 - d) ** 1.5).toFixed(4))); }
    g.fillStyle = r; g.fillRect(0, 0, size, size); return k;
  }
  function beam() {                                                               // one ray of the glint: a hair-thin line, brightest in the middle, gone at the ends
    const [k, g] = sheet(256, 16), q = lamp([255, 255, 255], 32, 5);
    for (let i = 0; i < 80; i++) { const d = Math.abs(i / 79 * 2 - 1), y = 6.4 * (1 - d) ** 2.2 + .8; g.globalAlpha = .6 * (1 - d) ** 1.2; g.drawImage(q, i / 79 * 244 - 1, 8 - y, 14, y * 2); }
    return k;
  }
  function recolor(c) {
    const rose = hex(c || '#ff5d8f'), violet = c ? blend(rose, hex('#6a5cff'), .45) : hex('#8d6bff'), white = [255, 255, 255];
    paint = { rose, white, glow: lamp(rose, 256, 5), halo: lamp(white, 256, 6), beam: beam(), cloud: [null, lamp(rose, 128, 3.2), lamp(violet, 128, 3.2)],
      dots: [lamp(white, 32, 3.2), lamp(blend(rose, white, .55), 32, 3.2), lamp(blend(violet, white, .6), 32, 3.2)] };
  }
  const put = (g, img, x, y, r, a) => { if (a > .003) { g.globalAlpha = a > 1 ? 1 : a; g.drawImage(img, x - r, y - r, r * 2, r * 2); } };
  const spot = (...a) => put(ctx, ...a), wash = (...a) => put(far, ...a);

  /* ---------------- size ---------------- */
  function fit() {
    const b = canvas.getBoundingClientRect(); w = b.width || innerWidth; h = b.height || innerHeight; scale = Math.min(2, window.devicePixelRatio || 1);
    const size = (k, x, y) => { if (k.width !== x || k.height !== y) { k.width = x; k.height = y; } };
    size(canvas, Math.round(w * scale), Math.round(h * scale)); size(haze, Math.ceil(w / SMALL), Math.ceil(h / SMALL));
    cx = w / 2; cy = h / 2; S = Math.max(w, h) * .62; draw(); wake();
  }

  /* ---------------- drawing ---------------- */
  function drawSky() {
    // a slow drift from side to side while you glide: the near stars shift against the far ones
    const dx = cam.x + Math.sin(age / 2900) * .017 * float, dy = cam.y + Math.sin(age / 3700 + 1) * .012 * float, half = Math.max(w, h) * .5;
    ctx.fillStyle = '#fff';
    for (const s of BAND) { const x = cx + (s.x - dx * .05) * half, y = cy + (s.y - dy * .05) * half; if (x > 0 && y > 0 && x < w && y < h) { ctx.globalAlpha = skyA * s.a; ctx.fillRect(x, y, s.s, s.s); } }
    for (const g of GLOW) wash(paint.cloud[g.c], cx + (g.x - dx * .05) * half, cy + (g.y - dy * .05) * half, g.r * half, skyA * .11);
    for (const c of CLOUDS) {
      const z = ((c.z - cam.z * .5) % 1 + 1) % 1 * .9 + .25, x = cx + ((((c.x - dx * .6) % 2 + 2) % 2) - 1) / z * S * .8, y = cy + ((((c.y + 1 - dy * .6) % 2 + 2) % 2) - 1) / z * S * .8, r = c.r / z * S * .8;
      if (x + r > 0 && x - r < w && y + r > 0 && y - r < h) wash(paint.cloud[c.c], x, y, r, skyA * .09 * soft(.25, .45, z) * (1 - soft(.95, 1.15, z)));
    }
    for (const s of STARS) {
      const z = ((s.z - cam.z) % 1 + 1) % 1; if (z < .035) continue;
      const x = cx + ((((s.x - dx) % 2 + 2) % 2) - 1) / z * S, y = cy + ((((s.y + 1 - dy) % 2 + 2) % 2) - 1) / z * S; if (x < -9 || y < -9 || x > w + 9 || y > h + 9) continue;
      const close = 1 - soft(.05, .3, z), r = clamp(1.25 * (.5 / z) ** .62 * (.7 + s.m * .9), .95, 5), a = skyA * (.46 + .54 * s.m) * soft(.035, .15, z) * (1 - .8 * soft(.72, 1, z));
      spot(paint.dots[s.c], x, y, r * 1.5, a); if (close > .02 && s.m > .5) spot(paint.dots[s.c], x, y, r * 5, a * close * .28);   // the closest ones have a faint glow, like things that are really near
    }
  }
  // His star, straight sides and all. While it flashes the sides bend in a little, the way light does.
  function outline(x, y, r, bend) {
    ctx.beginPath(); ctx.moveTo(x + SHAPE[0][0] * r, y + SHAPE[0][1] * r);
    for (let i = 1; i <= 8; i++) { const a = SHAPE[i - 1], b = SHAPE[i % 8], k = 1 - bend; ctx.quadraticCurveTo(x + (a[0] + b[0]) / 2 * r * k, y + (a[1] + b[1]) / 2 * r * k, x + b[0] * r, y + b[1] * r); }
    ctx.closePath();
  }
  function drawStar() {
    const { r, white, light, a, ray } = star;
    (r > 14 ? wash : spot)(paint.glow, cx, cy, r * 3.4 + 5, a * light * .6 * (1 - white * .6));
    (r > 18 ? wash : spot)(paint.halo, cx, cy, r * 2.3 + 4, a * light * white * .42);
    if (ray > .01) {                                                              // the glint: four long hair-thin rays and four short ones between them
      const line = (l, t, turn, k) => { ctx.save(); ctx.translate(cx, cy); ctx.rotate(turn); ctx.globalAlpha = clamp(a * ray * k); ctx.drawImage(paint.beam, -l, -t, l * 2, t * 2); ctx.restore(); };
      const l = FULL * mix(1.4, 4.6, ray), t = FULL * .2; line(l, t, 0, 1); line(l, t, TAU / 4, 1); line(l * .4, t * .8, TAU / 8, .7); line(l * .4, t * .8, TAU * 3 / 8, .7);
      spot(paint.halo, cx, cy, FULL * 1.5, a * ray * .8);
    }
    if (r > 2.4) {
      ctx.globalAlpha = a * soft(2.4, 7, r); ctx.fillStyle = css(blend(paint.rose, paint.white, white)); outline(cx, cy, r, .24 * ray); ctx.fill();
      spot(paint.halo, cx, cy, r * .62, a * (.34 + .5 * white));
    }
    if (r < 7) spot(paint.dots[0], cx, cy, 3.4 + r * .5, a * (1 - soft(3, 7, r)));
  }
  function draw() {
    if (!paint || !w) return;
    ctx.setTransform(scale, 0, 0, scale, 0, 0); ctx.globalAlpha = 1; ctx.clearRect(0, 0, w, h);
    far.setTransform(1 / SMALL, 0, 0, 1 / SMALL, 0, 0); far.clearRect(0, 0, w + SMALL, h + SMALL);
    drawSky(); drawStar(); ctx.globalAlpha = 1;
  }

  /* ---------------- time ---------------- */
  const enter = p => { phase = p; at = 0; from = { ...star }; start = shown; };
  // From where you are and as fast as you already go, to standing at the star: no hitch between gliding and arriving.
  const land = (t, ms) => { const v = Math.min(pace * ms, 3 * (1 - start)); return start + v * t * (1 - t) ** 2 + (1 - start) * t * t * (3 - 2 * t); };
  const tell = () => { if (!told) { told = true; on('arrive', phase); } };
  // While it loads: the nearer the star, the further the loading.
  function loading() {
    if (motion === 'off') return { r: FULL, white: 0, light: .8, a: 1, ray: 0 };
    const breath = Math.sin(age / 640) * flow, up = soft(0, 700, age), dim = mix(.5, 1, flow), p = shown;
    if (motion === 'calm') return { r: FULL, white: 0, light: (.62 + .3 * p + .12 * breath) * dim, a: up * mix(.6, 1, p) * mix(.75, 1, flow), ray: 0 };
    return { r: FULL / (1 + 13 * (1 - p) ** 1.7), white: .3 * (1 - p) ** 2, light: mix(.8, 1, p) * (1 + .08 * breath) * dim, a: Math.max(up, soft(.5, .9, p)) * dim, ray: 0 };
  }
  function toPoint(t) { const e = glide(t); return { r: from.r * (POINT.r / from.r) ** e, white: mix(from.white, 1, e), light: mix(from.light, POINT.light, e), a: mix(from.a, POINT.a, soft(.55, 1, t)), ray: 0 }; }
  function step(dt) {
    if (!(dt > 0)) return;   // a browser may say the same time for two pictures in a row: a speed worked out of no time is no number, and with it the star is gone and the sky never rests
    at += dt; age += dt; const full = motion === 'full';
    skyA = near(skyA, bright(), dt, phase === 'rest' ? 700 : 420); flow = near(flow, stopped ? 0 : 1, dt, 420); float = near(float, full && phase !== 'rest' ? flow : 0, dt, phase === 'rest' ? 500 : 900);
    if (phase === 'load') {
      const was = shown; shown = near(shown, target, dt, 420); pace = near(pace, (shown - was) / dt, dt, 90); star = loading();
      if (isReady && age > (full ? T.first : 360)) { if (!full) { enter('calm'); if (motion === 'off') at = T.calm; } else enter(hurry ? 'quick' : 'reach'); }
    } else if (phase === 'reach') {                                               // the rest of the way, without a jump
      const ms = mix(...T.reach, 1 - start), t = clamp(at / ms); shown = land(t, ms); star = loading(); if (t >= 1) enter('flash');
    }
    if (phase === 'flash') {                                                      // the glint on a tooth: up in a tenth of a second, once, and long enough to see
      const t = clamp(at / T.up), e = 1 - (1 - t) ** 3, on = clamp((at - T.up) / T.top), live = Math.sin(Math.PI * on);   // there at once; then the rays reach a little further and back, so it is never a still picture
      star = { r: from.r * mix(1, FLASH, e), white: e, light: mix(from.light, 1.24 + .1 * live, e), a: 1, ray: e * (.86 + .14 * live) };
      if (at >= T.up + T.top) { off = T.away; enter('away'); }
    } else if (phase === 'away') {                                                // back into space at once; the rays go out on the way
      const fall = 1 - clamp(at / T.fall); star = { ...toPoint(at / T.away), ray: fall * fall * from.ray }; if (at >= T.pageComes) tell(); if (at >= T.away) enter('rest');
    } else if (phase === 'quick') { star = { ...toPoint(at / off), ray: from.ray * clamp(1 - at / 90) }; tell(); if (at >= off) enter('rest'); }
    else if (phase === 'calm') {                                                  // no flash: the big star fades while the page does the opposite
      const t = clamp(at / T.calm); star = t < .5 ? { ...from, a: from.a * (1 - soft(0, .5, t)) } : { ...POINT, a: POINT.a * soft(.5, 1, t) }; if (t > .2) tell(); if (t >= 1) enter('rest');
    }
    if (phase === 'rest') { star = { ...POINT }; tell(); }
    // the camera: a slow start, a steady glide, then with the star into the distance, and a long, soft stop while the page comes
    const speed = !full || phase === 'rest' ? 0 : phase === 'away' ? .25 : phase === 'quick' ? .16 : (.042 + .03 * shown) * flow;
    cam.vz = near(cam.vz, speed, dt, phase === 'rest' ? 620 : phase === 'load' ? 1100 : 300); cam.z += cam.vz * dt / 1000;
    const spring = (v, to, speed) => { if (!full) return [to, 0]; const k = 6.4, d = v - to, n = (speed + k * d) * dt / 1000, e = Math.exp(-k * dt / 1000); return [to + (d + n) * e, (speed - k * n) * e]; };
    [cam.x, cam.vx] = spring(cam.x, cam.toX, cam.vx); [cam.y, cam.vy] = spring(cam.y, cam.toY, cam.vy);
  }
  // Behind the page the sky steps back a little, so that text on it stays easy to read.
  const bright = () => told && phase !== 'load' ? back : 1;
  const settled = () => phase === 'rest' && Math.abs(cam.vz) < .0014 && Math.abs(cam.vx) + Math.abs(cam.vy) < .0006 && Math.abs(cam.x - cam.toX) + Math.abs(cam.y - cam.toY) < .0004 && float < .01 && Math.abs(skyA - bright()) < .006;
  const still = () => motion === 'off' && phase === 'load' && !isReady && skyA > .995;
  function frame(now) {
    timer = 0; const gap = last ? now - last : 16.7; last = now;
    const t0 = performance.now(); step(Math.min(gap, 64)); draw(); const t1 = performance.now();
    stats.frames++; stats.drawn++; stats.draw += t1 - t0; if (stats.drawn > 2 && gap < 1000) stats.gaps.push(gap);
    if (settled()) { cam.vz = cam.vx = cam.vy = float = 0; last = 0; on('rest'); } else if (still()) last = 0; else timer = requestAnimationFrame(frame);
  }
  function wake() { if (!timer) { last = 0; timer = requestAnimationFrame(frame); } }

  /* ---------------- what the page calls ---------------- */
  recolor(color); addEventListener('resize', fit);
  return {
    open(o) {
      motion = o.motion || motion; phase = 'load'; at = age = target = shown = 0; isReady = hurry = stopped = told = false; flow = 1; off = T.quick; skyA = motion === 'off' ? 1 : Math.min(skyA, .2); cam.vz = 0;
      Object.assign(stats, { gaps: [], draw: 0, drawn: 0 }); star = loading(); fit(); wake();
    },
    progress(p) { target = clamp(Math.max(target, p)); if (motion !== 'off') wake(); },
    ready() { isReady = true; target = 1; wake(); },
    fail() { stopped = true; wake(); }, retry() { stopped = false; wake(); },
    skip() { hurry = true; if (['reach', 'flash', 'away'].includes(phase)) enter('quick'); wake(); return phase; },
    look(x, { now, up } = {}) { if (!now && place !== null) cam[up ? 'toY' : 'toX'] += (x - place) * .2; place = x; wake(); },
    bright(v) { back = clamp(v, .5, 1); wake(); },
    motion(m) { motion = m; wake(); }, color(c) { recolor(c); draw(); }, fit,
    get phase() { return phase; }, get center() { return [cx, cy]; }, get side() { return [cam.x, cam.y]; }, get moving() { return !!timer; }, get star() { return { ...star }; }, stats, step, draw, T,
  };
};

// The loading screen (#splash, index.html) and how the page comes in. main.js says what has arrived:
//   Entrance.start(text)  the page's scripts all run; text = what is read next      Entrance.step(p)  that much is in
//   Entrance.wait([[text, promise], …])  the last things to read: each counts as it comes in, and the line names the first that hasn't
//   await Entrance.ready(plain)  everything is in: ends when the page may be used. plain = without the flash (something is wrong)
// With the new look there are two pages and one space, the frame's (frame.html). The page inside it only tells the frame how far it is,
// and its parts come from the same star in the same moment.
const Entrance = (() => {
  let above = null; try { above = parent !== window && new URLSearchParams(location.search).has('inside') && parent.NorthstarFrame.entrance; } catch {}
  if (above) { document.addEventListener('load', e => above.file(e.target), true); return above; }
  const splash = document.getElementById('splash'), line = document.getElementById('splashText'), root = document.documentElement;
  const less = matchMedia('(prefers-reduced-motion: reduce)'), motion = () => root.dataset.motion || (less.matches ? 'calm' : 'full');
  const more = document.getElementById('splashMore'), name = document.createElement('span'), num = document.createElement('span');
  let installing = !!line.textContent; const FILES = +document.currentScript.dataset.files, STALL = 3000, QUIET = 15000;   // this long with nothing coming in: the line says so; the page isn't coming
  let sky = null, started = false, whole = false, failed = false, inside = false, done = null, p = 0, now = 'Loading the interface', turned = -1e9, quiet = 0, seen = performance.now(), stalled = false;

  // The line: what is waited for right now, and how much of everything is in. Both only from what really arrived, never from a clock.
  // A name fades when it changes, a number just counts. What is being installed (the gateway puts it there) stays instead: that takes longest.
  const put = (e, text) => { if (e.to === text) return; e.to = text; unseen([e], () => { e.textContent = e.to; }); };
  // Changes words while they are out of sight, and looks whether they are: on a busy computer a fade begins later than any clock says. The newest change of a line wins.
  function unseen(list, change) {
    const me = {}, look = () => {
      if (list.some(e => e.by !== me)) return; if (!document.hidden && list.some(e => +getComputedStyle(e).opacity > .05)) return requestAnimationFrame(look);
      change(); for (const e of list) e.classList.remove('turn');
    };
    for (const e of list) { e.by = me; e.classList.add('turn'); } look();
  }
  // Words that are set at once, and nothing that was still on its way comes after them.
  const at = (...list) => { for (const e of list) { e.by = null; e.classList.remove('turn'); } };
  const both = () => { at(line, name, num); line.replaceChildren(name, num); name.textContent = name.to = now; num.textContent = ` · ${Math.floor(p * 100 + 1e-6)}%`; };
  num.setAttribute('aria-hidden', 'true'); if (!installing) both();
  function step(to) {
    p = Math.max(p, to); if (sky) sky.progress(p); splash.style.setProperty('--p', p); if (!failed) num.textContent = ` · ${Math.floor(p * 100 + 1e-6)}%`;   // what still comes in later leaves the words of a failure as they are
    quiet = 0; if (stalled) { stalled = false; if (!failed) put(more, ''); if (sky) sky.retry(); }
  }

  // Every file of the page counts, as it comes in; what main.js reads after them is the rest.
  const have = new Set(), isFile = t => t && (t.tagName === 'SCRIPT' && t.src || t.tagName === 'LINK' && t.rel === 'stylesheet');
  const file = t => { if (started || !isFile(t)) return; have.add(t); if (FILES) step(.7 * Math.min(1, have.size / FILES)); };
  document.addEventListener('load', e => file(e.target), true);   // on the document: a file's own load never reaches the window
  // The first file that isn't in yet belongs to the last data-step before it (index.html).
  function waitsFor() { let at = ''; for (const [d] of pages()) for (const e of d.querySelectorAll('link[rel=stylesheet], script[src]')) { at = e.dataset.step || at; if (!have.has(e)) return at; } }
  function look() {
    const t = performance.now(); quiet += Math.min(t - seen, 500); seen = t;   // a phone that was put away in between didn't wait
    if (!started) { now = waitsFor() || now; if (quiet > QUIET && !whole) return fail(); }
    if (!installing && t - turned > 400 && name.to !== now) { turned = t; put(name, now); }   // long enough to read: what went by faster is left out
    if (quiet < STALL) return;
    const text = `No data received for ${Math.floor(quiet / 1000)} s`;
    if (stalled) { more.to = text; if (!more.classList.contains('turn')) more.textContent = text; } else { stalled = true; put(more, text); if (sky) sky.fail(); }   // the space stands still too, until something comes
  }
  let watch = setInterval(look, 100);
  // A page that isn't complete never shows: it says so, and Try again asks for it once more.
  function fail() {
    if (started || whole || failed) return; failed = true; clearInterval(watch); if (sky) sky.fail(); const b = document.getElementById('splashAgain'); b.onclick = () => location.reload();
    const first = installing ? line : name, why = `Stopped at ${Math.floor(p * 100)}% while ${now[0].toLowerCase() + now.slice(1)}. The connection to your computer was lost, or the computer is busy.`;
    unseen([first, num, more], () => { splash.classList.add('failed'); num.textContent = ''; first.textContent = first.to = "Northstar didn't load completely"; more.textContent = more.to = why; b.hidden = false; });   // the failure's words need more room
  }
  // The frame's own scripts run after all (frame.js): what was said about them goes again. From here on the frame itself says what is missing.
  function here() {
    whole = true; if (!failed) return; failed = false; splash.classList.remove('failed'); at(line, name, num, more); more.textContent = more.to = ''; document.getElementById('splashAgain').hidden = true; if (!installing) both();
    quiet = 0; stalled = false; clearInterval(watch); watch = setInterval(look, 100); if (sky) sky.retry();
  }
  addEventListener('load', () => setTimeout(() => { if (!started) now = waitsFor() || now; fail(); }));

  // Every part starts smaller, along the line between its place and the star: that is what it looks like when it comes from
  // there. First the frame, then what is in it. Only what is on the screen moves.
  const PARTS = '#sections, #bar, .own > *, .siderail, .top > *, .canvas, .hero-inner > *, .stage > .meta, .stage > .strip, .composer, .arch-head, .grid, .chat-rail, .chat-main, .chat-hero > *, .chat-compose, #chat-page > .list, #chat-page .thread, #chat-page .start, #chat-page .foot, .code-pane, .vc, .code-hero, .code-hero > *, .codev > .sec-head, .proj-grid, .tips-wrap, .boot, .foot, .welcome > *, .wc-body > *, .wc-foot';
  const IN = 'cubic-bezier(.16, .84, .3, 1)';
  // This page and, in the frame, the one inside it, each with its place on the screen.
  function pages() { const f = document.getElementById('old'); let d = null; try { d = f && f.contentDocument; } catch {} if (!d || !d.body) return [[document, 0, 0]]; const r = f.getBoundingClientRect(); return [[document, 0, 0], [d, r.left, r.top]]; }
  function come(short) {
    if (motion() === 'off') return;
    const x = innerWidth / 2, y = innerHeight / 2, all = [];
    for (const [d, dx, dy] of pages()) for (const e of d.querySelectorAll(PARTS)) { const q = e.getBoundingClientRect(), r = { left: q.left + dx, top: q.top + dy }; if (q.width && q.height && r.top < innerHeight && r.top + q.height > 0 && r.left < innerWidth && r.left + q.width > 0 && getComputedStyle(e).visibility === 'visible') all.push([e, r]); }
    if (motion() === 'calm') { for (const [e] of all) if (!e.parentElement.closest(PARTS)) e.animate({ opacity: [0, 1] }, { duration: 320, easing: 'ease-out' }); return; }
    for (const [d] of pages()) d.querySelector('.top')?.animate({ opacity: [0, 1] }, { duration: short ? 260 : 700 });   // its dark band stays where it is
    all.forEach(([e, r], n) => {
      e.style.transformOrigin = `${(x - r.left).toFixed()}px ${(y - r.top).toFixed()}px`;
      e.animate([{ opacity: 0, transform: 'scale(.55)', easing: IN }, { opacity: 1, offset: .6, easing: IN }, { transform: 'none' }], { duration: short ? 460 : 1150, delay: n * (short ? 22 : 120), fill: 'backwards' })
        .finished.catch(() => {}).then(() => { e.style.transformOrigin = ''; });
    });
  }
  function arrive(phase) {
    if (inside) return; inside = true; splash.classList.add('done'); removeEventListener('pointerdown', skip, true); removeEventListener('keydown', skip, true);
    try { come(phase !== 'away'); } catch {}   // an old browser: the page is simply there
    done();
  }
  // Panels blur what is behind them. While the sky moves there, that would be worked out again for every picture (base.css).
  const moves = on => { for (const [d] of pages()) d.body.classList.toggle('sky-moves', on); };

  try {
    sky = Space(document.getElementById('sky'), document.getElementById('haze'), { color: root.style.getPropertyValue('--accent').trim(), on: (e, phase) => { if (e === 'arrive') arrive(phase); else moves(false); } });
    moves(true); sky.open({ motion: motion() }); splash.classList.add('drawn', motion());
  } catch (e) { sky = null; console.error('The space could not be drawn', e); }
  // A press or a key opens the page without the flash, as soon as it is there.
  function skip(e) { if (!sky || failed || e.target.closest && e.target.closest('button') || e.type === 'keydown' && (e.key === 'Tab' || e.key === 'Shift' || e.metaKey || e.ctrlKey || e.altKey)) return; sky.skip(); }
  addEventListener('pointerdown', skip, true); addEventListener('keydown', skip, true);
  document.addEventListener('visibilitychange', () => { if (!document.hidden && sky) sky.draw(); });   // a phone may have thrown the picture away

  return {
    start(text) { here(); started = true; now = text; step(.7); }, step, file, here,
    installs(text) { installing = true; put(line, text); },   // the frame hears it with the settings, because the page it keeps on the device says nothing of the kind
    wait(list) {
      const left = [...list], from = p, next = () => { if (left.length) now = left[0][0]; }; next();
      for (const x of list) Promise.resolve(x[1]).catch(() => {}).then(() => { left.splice(left.indexOf(x), 1); next(); if (done) return; step(from + (1 - from) * (1 - left.length / list.length)); });
    },
    ready(plain) {
      return new Promise(r => {
        done = r; clearInterval(watch); if (!sky) return arrive(); if (plain) sky.skip(); step(1); splash.classList.add('ready'); sky.ready();
        setTimeout(() => { if (!document.hidden) arrive(); }, 5000);   // whatever happens to the picture, the page comes
      });
    },
    // The section a start opens is where you arrive: until the page is there, nothing moves but the entrance itself.
    come, look(x, o = {}) { if (!sky) return; const now = o.now || !inside; if (!now) moves(true); sky.look(x, { ...o, now }); },
    bright(v) { if (!sky) return; if (inside) moves(true); sky.bright(v); }, color(c) { if (sky && (!c || /^#[0-9a-f]{6}$/i.test(c))) sky.color(c); },
    get resting() { return inside && !(sky && sky.moving); }, sky,
  };
})();
