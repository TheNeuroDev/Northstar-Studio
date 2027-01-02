// Northstar's frame: what lies between the stars. Worlds and a galaxy, drawn on this device from one random number: nothing is
// downloaded, no photo is used, and a blue world with green land (Earth) is never drawn. The stars themselves are space.js.
// A scene is one still picture. Only sixteen twinkles and a rare visitor move, and they rest 25 seconds after the last input.
// Map: AGENTS.md "Code map". Readability over every scene: tests\frame_e2e.js sky.
import { $, motion } from 'kit';

const root = document.documentElement;
let have = { planets: true, galaxies: false }, seed = 1, size = [0, 0];
const paper = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return c; };

/* ---------------- drawing ---------------- */
const rng = s => () => { s = (s + 0x6D2B79F5) | 0; let t = Math.imul(s ^ s >>> 15, 1 | s); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
const DARK = a => `rgba(3,3,8,${a})`;
function glow(g, x, y, r, col, a) { const q = g.createRadialGradient(x, y, 0, x, y, r); q.addColorStop(0, `hsla(${col}, ${a})`); q.addColorStop(1, `hsla(${col}, 0)`); g.fillStyle = q; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); }
// Very faint light in 256 steps shows its steps as rings. A fine grain over what was drawn hides them.
function grain(g, w, h, r) {
  const n = 192, t = paper(n, n), q = t.getContext('2d'), im = q.createImageData(n, n), d = im.data;
  for (let i = 0; i < d.length; i += 4) { const light = r() < .5; d[i] = d[i + 1] = d[i + 2] = light ? 255 : 0; d[i + 3] = Math.round(255 * (light ? .024 : .06) * r()); }
  q.putImageData(im, 0, 0); g.save(); g.globalCompositeOperation = 'source-atop'; g.fillStyle = g.createPattern(t, 'repeat'); g.fillRect(0, 0, w, h); g.restore();
}
// Text must read over the brightest thing that a start can draw, also with see-through windows. So no patch is brighter than this: above
// it the scene is thinned out, softly. Single stars are too small to count, and stay.
const CEIL = 100;
function tame(g, cv) {
  const q = 4, m = paper(Math.ceil(cv.width / q), Math.ceil(cv.height / q)), s = m.getContext('2d', { willReadFrequently: true }); s.imageSmoothingQuality = 'high'; s.drawImage(cv, 0, 0, m.width, m.height);
  const im = s.getImageData(0, 0, m.width, m.height), d = im.data; let any = false;
  for (let i = 0; i < d.length; i += 4) { const e = Math.max(d[i], d[i + 1], d[i + 2]) * d[i + 3] / 255, cut = e > CEIL ? 1 - CEIL / e : 0; d[i] = d[i + 1] = d[i + 2] = 0; d[i + 3] = Math.round(cut * 255); any = any || cut > 0; }
  if (!any) return; s.putImageData(im, 0, 0);
  g.save(); g.setTransform(1, 0, 0, 1, 0, 0); g.globalCompositeOperation = 'destination-out'; g.imageSmoothingQuality = 'high'; g.drawImage(m, 0, 0, cv.width, cv.height); g.restore();
}
// The galaxy is the sky's own band of stars (space.js, BAND: the line y = -.42 x through the middle): thousands more along that line, a little gas
// between them, and dust in front. So it lies where the stars already are.
function galaxy(g, w, h, r) {
  const half = Math.max(w, h) / 1.08 * .5, hue = [330, 265, 215, 28][Math.floor(r() * 4)], core = (r() - .5) * 1.1, fat = .75 + .5 * r();
  const bell = () => (r() + r() + r()) / 1.5 - 1, wide = t => .3 * (1 - .35 * Math.abs(t)) * fat, at = (t, d) => [w / 2 + t * half, h / 2 + (-.42 * t + d) * half], near = (v, by) => (hue + (r() - .5) * by + v) % 360;
  const q = 2, c = paper(Math.ceil(w / q), Math.ceil(h / q)), s = c.getContext('2d'); s.scale(1 / q, 1 / q); s.globalCompositeOperation = 'lighter';
  for (let i = 0; i < 700; i++) {
    const t = r() * 2.6 - 1.3, mid = Math.exp(-(((t - core) / .5) ** 2)), [x, y] = at(t, bell() * wide(t) * .5);
    glow(s, x, y, (.02 + .07 * r()) * half, mid > .5 && r() < .6 ? `${28 + 16 * r()}, 55%, 70%` : `${near(360, 50)}, ${35 + 25 * r()}%, ${55 + 10 * r()}%`, (.02 + .07 * mid) * (.3 + r()));
  }
  for (let k = 0; k < 16; k++) { const t = r() * 2.2 - 1.1, d = bell() * wide(t) * .35; for (let i = 0; i < 10; i++) { const [x, y] = at(t + (r() - .5) * .09, d + (r() - .5) * .05); glow(s, x, y, (.01 + .025 * r()) * half, `${near(360, 40)}, 45%, 66%`, .04 + .07 * r()); } }
  s.globalCompositeOperation = 'destination-out';   // dust takes the gas away, so the dark of space shows through
  for (let k = 0; k < 5; k++) { let t = -1.2 + .5 * r(), d = (r() - .5) * .08; const end = t + .7 + 1.2 * r(); while (t < end) { t += .006 + .012 * r(); d = (d + (r() - .5) * .014) * .97; const [x, y] = at(t, d * fat); glow(s, x, y, (.006 + .022 * r()) * half, '0, 0%, 0%', .25 + .5 * r()); } }
  // Soft, so a quarter of the size is enough. Not drawn at that size: a browser dithers in a pattern 2 pixels wide, and enlarged that was a grid. So it is halved first, which averages it away.
  const small = paper(Math.ceil(c.width / 2), Math.ceil(c.height / 2)); small.getContext('2d').drawImage(c, 0, 0, c.width / 2, c.height / 2);
  g.imageSmoothingQuality = 'high'; g.drawImage(small, 0, 0, small.width * 4, small.height * 4); g.globalCompositeOperation = 'lighter';
  for (let i = 0; i < 5200; i++) {
    const t = r() * 2.6 - 1.3, b = bell() * (r() < .2 ? 2.1 : 1), [x, y] = at(t, b * wide(t)), z = .5 + 1.2 * r() ** 4, warm = r();
    g.fillStyle = `rgba(${warm < .2 ? 255 : 235 + 20 * warm | 0},${232 + 18 * r() | 0},${warm < .2 ? 205 : 255},${((.08 + .55 * r() ** 2) * (1 - Math.min(.8, Math.abs(b) * .6))).toFixed(3)})`; g.fillRect(x, y, z, z);
  }
  g.globalCompositeOperation = 'source-over';
}
// One world: soft bands or plain, and only a crescent of it in the light.
function ball(g, x, y, R, r, hue, lit, dark) {
  g.save(); g.beginPath(); g.arc(x, y, R, 0, 7); g.clip();
  const bands = r() < .65, tip = (r() - .5) * .5, sat = 16 + 22 * r(); g.fillStyle = `hsl(${hue}, ${sat}%, ${30 + 8 * r()}%)`; g.fillRect(x - R, y - R, 2 * R, 2 * R);
  g.translate(x, y); g.rotate(tip);
  if (bands) for (let b = -R; b < R;) { const th = R * (.008 + .045 * r()); g.fillStyle = `hsla(${hue + (r() - .5) * 22}, ${sat + (r() - .5) * 16}%, ${20 + 36 * r()}%, ${.1 + .22 * r()})`; g.fillRect(-R * 1.2, b - th * .3, R * 2.4, th * 1.6); b += th; }
  else for (let i = 0; i < 60; i++) glow(g, (r() - .5) * 2 * R, (r() - .5) * 2 * R, R * (.05 + .2 * r()), `${hue + (r() - .5) * 30}, ${sat}%, ${16 + 30 * r()}%`, .2);
  g.rotate(-tip); g.translate(-x, -y);
  const n = Math.hypot(...lit) || 1, lx = lit[0] / n, ly = lit[1] / n, shade = (q, ...l) => { for (const [at, a] of l) q.addColorStop(at, DARK(a)); g.fillStyle = q; g.fillRect(x - R, y - R, 2 * R, 2 * R); };
  shade(g.createRadialGradient(x + lx * R * 1.05, y + ly * R * 1.05, R * .05, x + lx * R * .55, y + ly * R * .55, R * 1.7), [0, 0], [.22, .42 * dark], [.45, .86 * dark], [1, .985 * dark]);
  shade(g.createRadialGradient(x, y, R * .7, x, y, R), [0, 0], [1, .5]); g.restore();
  const turn = Math.atan2(ly, lx); g.lineCap = 'round';   // the air, catching the light
  for (const [wide, a, half] of [[R * .05, .05, 1.15], [R * .022, .12, .95], [Math.max(1, R * .007), .5, .75]]) { g.strokeStyle = `hsla(${hue}, 70%, 84%, ${a})`; g.lineWidth = wide; g.beginPath(); g.arc(x, y, R, turn - half, turn + half); g.stroke(); }
}
// A large world at the edge of the window, or (far) a whole one further away. Sometimes with a ring or a moon.
function planet(g, w, h, r, far) {
  const hue = [24, 38, 12, 285, 322, 262, 186, 48][Math.floor(r() * 8)], left = r() < .5, low = r() < .7, turn = r() * 6.283, tall = Math.min(h, w * 1.25), R = tall * (far ? .03 + .085 * r() : .32 + .5 * r());   // tall: a phone's window is high, and its worlds aren't wider than it
  const x = far ? w * (left ? .06 + .16 * r() : .78 + .16 * r()) : left ? -R * (.3 + .3 * r()) + w * .04 : w + R * (.3 + .3 * r()) - w * .04, y = far ? h * (.16 + .62 * r()) : low ? h + R * (.15 + .4 * r()) - h * .1 : -R * (.25 + .4 * r()) + h * .12;
  const lit = far ? [Math.cos(turn), Math.sin(turn)] : [(left ? 1 : -1) * (.5 + .5 * r()), (low ? -1 : 1) * (.5 + .5 * r())], ring = r() < (far ? .35 : .45), tilt = far ? (r() - .5) * 1.1 : (left ? -1 : 1) * (.15 + .4 * r()), dark = far ? .8 : 1;
  const hoop = front => { g.save(); g.translate(x, y); g.rotate(tilt); for (let i = 0; i < 7; i++) { g.strokeStyle = `hsla(${hue + 12}, 26%, ${62 + 4 * i}%, ${(.05 + .06 * r()) * (front ? 1 : .6) * (far ? 1.6 : 1)})`; g.lineWidth = R * (.012 + .02 * r()); g.beginPath(); g.ellipse(0, 0, R * (1.32 + .075 * i), R * (.2 + .012 * i), 0, front ? 0 : Math.PI, front ? Math.PI : 2 * Math.PI); g.stroke(); } g.restore(); };
  if (ring) hoop(false); ball(g, x, y, R, r, hue, lit, dark); if (ring) hoop(true);
  if (r() > (far ? .3 : .55)) return;
  const by = r() * 6.283, out = R * (2 + 1.2 * r()), m = R * (far ? .12 + .1 * r() : .04 + .05 * r()), side = R * (1.2 + .5 * r());
  ball(g, far ? x + Math.cos(by) * out : left ? x + side : x - side, far ? y + Math.sin(by) * out * .6 : y + (low ? -1 : 1) * R * (.45 + .4 * r()), m, r, (hue + 180 + 60 * r()) % 360, lit, dark);
}
// All of it, on any canvas. Worlds and galaxy have a line of numbers each, so turning one on or off doesn't change the other.
export function paint(cv, w, h, k, seed, { planets, galaxies }) {
  cv.width = Math.round(w * k); cv.height = Math.round(h * k); const g = cv.getContext('2d'), r = rng(seed); g.setTransform(k, 0, 0, k, 0, 0);
  if (galaxies) galaxy(g, w, h, rng(seed ^ 0x5bd1e995));
  if (planets) { const m = r(); if (m < .45) planet(g, w, h, r, false); else if (m < .8) { planet(g, w, h, r, true); if (r() < .3) planet(g, w, h, r, true); } else { planet(g, w, h, r, false); planet(g, w, h, r, true); } }
  if (planets || galaxies) { tame(g, cv); grain(g, w, h, r); }
}

/* ---------------- on the page ---------------- */
const fresh = () => 10000 + Math.floor(Math.random() * 90000);
function draw() {
  const cv = $('#scene'); size = [innerWidth, innerHeight]; try { paint(cv, Math.max(320, innerWidth * 1.08), Math.max(240, innerHeight * 1.08), Math.min(1.5, devicePixelRatio || 1), seed, have); } catch (e) { cv.width = 1; console.error('The environment could not be drawn', e); }
  cv.dataset.seed = seed; cv.classList.add('drawn');
}
// Another picture comes in place of this one: the old one fades out first.
let swap = 0;
function change() { const cv = $('#scene'); clearTimeout(swap); if (!cv.classList.contains('drawn') || motion() === 'off') return draw(); cv.classList.remove('drawn'); swap = setTimeout(draw, 260); }
export function show(what) { if (what.planets === have.planets && what.galaxies === have.galaxies) return; have = { ...what }; change(); }
export function another() { seed = fresh(); change(); return seed; }
export const number = () => seed;
// The scene is part of the sky, so it moves as the sky's band of stars does when the section changes (space.js, Space.look: from the section
// you are at to x, times .2, and the band goes along by .05 of half the window). now: that is where you are, and nothing moves.
let at = null; const off = { x: 0, y: 0 };
export function place(x, { now, up }) {
  if (!now && at !== null) off[up ? 'y' : 'x'] -= (x - at) * .005 * Math.max(innerWidth, innerHeight); at = x;
  const cv = $('#scene'); cv.classList.toggle('glides', !now && motion() === 'full'); cv.style.transform = `translate(${off.x.toFixed(1)}px, ${off.y.toFixed(1)}px)`;
}

/* ---------------- what moves, and when it rests ---------------- */
let idle = 0, next = 0;
function stir() { delete root.dataset.idle; clearTimeout(idle); idle = setTimeout(() => { root.dataset.idle = ''; }, 25000); }   // the mouse only wakes it: nothing follows it
export function hears(w) { for (const k of ['pointermove', 'pointerdown', 'keydown', 'touchstart', 'wheel']) w.addEventListener(k, stir, { passive: true }); }
// A visitor now and then, never the same twice: a fast shooting star, or a slow comet.
function visitor() {
  clearTimeout(next); next = setTimeout(visitor, 9000 + Math.random() * 16000); const c = $('#comet'), rnd = Math.random;
  if (motion() !== 'full' || 'idle' in root.dataset || document.hidden || !c.animate || !$('#splash.done')) return;
  const slow = rnd() < .3, x = rnd() * innerWidth, y = rnd() * innerHeight * .6, a = (rnd() * .9 + .15) * (rnd() < .5 ? 1 : -1) + (rnd() < .5 ? 0 : Math.PI), far = (slow ? .35 : .55) * innerWidth; c.classList.toggle('slow', slow);
  c.animate([{ opacity: 0, transform: `translate(${x}px, ${y}px) rotate(${a}rad)` }, { opacity: slow ? .55 : .9, offset: .2 }, { opacity: slow ? .5 : .7, offset: .7 }, { opacity: 0, transform: `translate(${x + Math.cos(a) * far}px, ${y + Math.sin(a) * far}px) rotate(${a}rad)` }], { duration: slow ? 7000 : 1100, easing: 'ease-out' });
}
// keep: the number of an environment that stays, or 0 for a new one at each start.
export function start(what, keep) {
  have = { ...what }; seed = keep || fresh(); const r = rng(seed ^ 77);
  $('#twinkles').replaceChildren(...Array.from({ length: 16 }, () => { const i = document.createElement('i'); i.style.cssText = `left:${(r() * 100).toFixed(1)}%;top:${(r() * 100).toFixed(1)}%`; i.style.setProperty('--d', (2.5 + 5 * r()).toFixed(1) + 's'); i.style.setProperty('--w', (-6 * r()).toFixed(1) + 's'); return i; }));
  setTimeout(draw);   // after the first picture of the page: the star doesn't wait for it
  // Drawn anew only for a window of another shape. A phone's own bars, or its keyboard, only stretch it a little.
  let soon = 0; addEventListener('resize', () => { clearTimeout(soon); soon = setTimeout(() => { if (Math.abs(innerWidth - size[0]) > 8 || innerHeight > size[1] * 1.15) draw(); }, 300); });
  hears(window); stir(); next = setTimeout(visitor, 9000);
}
