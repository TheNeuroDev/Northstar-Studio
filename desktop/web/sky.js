// Northstar page: a shooting star now and then on the star field (base.css .starfield). The stars themselves stay still.
// About every 15 seconds one crosses a random spot of the star field in front (the welcome screen's while it is open,
// otherwise the page's). None while the page is hidden or the system asks for reduced motion.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const ShootingStars = (() => {
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const rnd = (a, b) => a + Math.random() * (b - a);
  function shoot() {
    const w = document.getElementById('welcome'), field = (w && !w.hidden && w.querySelector('.starfield')) || document.querySelector('.ambient .starfield');
    const m = document.documentElement.dataset.motion;
    if (!field || document.hidden || (m ? m !== 'full' : still.matches)) return;
    const s = document.createElement('span'); s.className = 'shoot';
    s.style.left = rnd(5, 70) + '%'; s.style.top = rnd(4, 60) + '%'; s.style.setProperty('--a', rnd(12, 38).toFixed(1) + 'deg');
    s.addEventListener('animationend', () => s.remove(), { once: true }); setTimeout(() => s.remove(), 3000);
    field.append(s);
  }
  (function next() { setTimeout(() => { shoot(); next(); }, rnd(12000, 18000)); })();
  return { shoot };
})();
