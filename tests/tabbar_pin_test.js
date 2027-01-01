// Phone tab bar stays put while iOS rubber-bands the page (desktop/web/views.js, the visualViewport block), without a browser:
// the block runs in a Node sandbox with a fake visual viewport, scroll position and tab bar.
//   node tests\tabbar_pin_test.js
// Checks: a normal page leaves the bar alone; when the layout viewport is left short of the screen (iOS after the keyboard)
// the bar moves down to the screen's bottom; while the page is pulled past its top or bottom (scrollY outside 0..max, where
// the viewport numbers move with the pull) the bar keeps its place, and it is measured again once the page springs back;
// a focused field and a zoomed page leave it at 0; while the bar itself comes in with the page (space.js) it isn't measured; the desktop layout is never moved.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'views.js'), 'utf8');
const start = SRC.indexOf('if (window.visualViewport) {'), end = SRC.indexOf('\nfunction applyView', start);
if (start < 0 || end < 0) { console.log('FAIL could not find the visualViewport block in views.js'); process.exit(1); }
const BLOCK = SRC.slice(start, end);
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };

// H: screen height. base: where the bar's bottom sits before --vv-b moves it. Page 3000 px tall.
function page() {
  const W = { H: 844, base: 844, scrollY: 0, vvTop: 0, vvH: 844, scale: 1, phone: true, typing: false, height: 3000 };
  const listeners = [], frames = [], props = {};
  const on = (t, e, f) => listeners.push([t, e, f]);
  const vv = { get offsetTop() { return W.vvTop; }, get height() { return W.vvH; }, get scale() { return W.scale; }, addEventListener: (e, f) => on('vv', e, f) };
  const shift = () => parseInt(props['--vv-b'] || '0', 10);
  const rail = { getBoundingClientRect: () => ({ bottom: W.flying ? W.base * .7 : W.base + shift() }), getAnimations: () => W.flying ? [W.flying] : [] };
  const root = { style: { setProperty: (k, v) => { props[k] = v; } } };
  const sb = {
    $: () => rail, PHONE: '(max-width: 640px)', matchMedia: () => ({ matches: W.phone }),
    requestAnimationFrame: f => { frames.push(f); return frames.length; },
    document: { documentElement: root, scrollingElement: { get scrollHeight() { return W.height; } }, get activeElement() { return { matches: () => W.typing }; } },
    get scrollY() { return W.scrollY; }, get innerHeight() { return W.H; },
  };
  sb.window = { visualViewport: vv, addEventListener: (e, f) => on('window', e, f) };
  sb.visualViewport = vv;
  vm.runInNewContext(BLOCK, sb);
  const fire = (t = 'window', e = 'scroll') => { for (const [tt, ee, f] of listeners) if (tt === t && ee === e) f(); while (frames.length) frames.shift()(); };
  fire('none', 'none');   // the first measure the block asks for itself
  return { W, fire, shift };
}

{ const p = page(); let land; p.W.flying = { finished: { then: f => { land = f; } } }; p.fire('window', 'resize');
  check(p.shift() === 0, `while the bar comes in with the page it isn't moved (${p.shift()} px)`);
  p.W.flying = null; land(); p.fire('none', 'none'); check(p.shift() === 0, 'and once it stands it is where it belongs'); }
{ const p = page();
  check(p.shift() === 0, 'a normal page leaves the tab bar where it is');
  p.W.base = 544; p.fire('vv', 'resize');
  check(p.shift() === 300, `layout viewport left 300 px short (iOS after the keyboard): the bar moves down 300 px (got ${p.shift()})`);
  p.W.base = 844; p.fire();
  check(p.shift() === 0, 'once iOS puts the viewport back, the bar goes back to 0');
}
{ const p = page();
  // Pulled 150 px past the top: the page shows 150 px of background over the header, and the viewport numbers move with the pull.
  p.W.scrollY = -150; p.W.vvTop = -150; p.W.base = 844 + 150; p.fire(); p.fire('vv', 'scroll');
  check(p.shift() === 0, `pulled past the top: the tab bar keeps its place (got ${p.shift()}, the bug moved it ${-150 + 844 - (844 + 150)})`);
  p.W.scrollY = 0; p.W.vvTop = 0; p.W.base = 844; p.fire('window', 'scrollend');
  check(p.shift() === 0, 'sprung back: measured again, still in place');
  const max = p.W.height - p.W.H;
  p.W.scrollY = max + 120; p.W.vvTop = 120; p.W.base = 844 - 120; p.fire();
  check(p.shift() === 0, `pulled past the bottom: the tab bar keeps its place (got ${p.shift()})`);
  p.W.scrollY = max; p.W.vvTop = 0; p.W.base = 844; p.fire();
  check(p.shift() === 0, 'sprung back at the bottom: still in place');
}
{ const p = page();
  p.W.base = 544; p.fire('vv', 'resize');
  p.W.scrollY = -80; p.W.vvTop = -80; p.W.base = 544 + 80; p.fire();
  check(p.shift() === 300, `a bar already moved for iOS's short viewport keeps that move while the page bounces (got ${p.shift()})`);
  p.W.scrollY = 0; p.W.vvTop = 0; p.W.base = 544; p.fire();
  check(p.shift() === 300, 'and is measured again after the bounce, still at the screen\'s bottom');
}
{ const p = page();
  p.W.base = 544; p.W.typing = true; p.fire('window', 'focusin');
  check(p.shift() === 0, 'a focused field: the open keyboard doesn\'t lift the bar');
  p.W.typing = false; p.W.scale = 1.5; p.fire('vv', 'resize');
  check(p.shift() === 0, 'a zoomed page: the bar isn\'t moved');
  p.W.scale = 1; p.W.phone = false; p.fire('window', 'resize');
  check(p.shift() === 0, 'desktop layout: the side rail is never moved');
}
console.log(fails ? `${fails} failed` : 'all passed');
process.exit(fails ? 1 : 0);
