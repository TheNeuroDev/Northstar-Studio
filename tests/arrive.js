// The page comes in through its entrance (desktop\web\space.js), about 1.6 seconds after everything is in: page_start_e2e.js
// checks that. Every other page test wants the page itself: `const page = await arrive(ctx.newPage())` makes goto and reload
// press it away, as a person can, and go on once the page stands where it belongs. Pages without it are left alone.
module.exports = async coming => {
  const page = await coming;
  for (const k of ['goto', 'reload']) {
    const go = page[k].bind(page);
    page[k] = async (...a) => {
      const r = await go(...a);
      await page.waitForFunction(() => { const s = document.getElementById('splash'); if (!s) return document.readyState !== 'loading';
        if (typeof Entrance !== 'undefined' && Entrance.sky && !s.classList.contains('done')) Entrance.sky.skip();
        return s.classList.contains('done') && !document.getAnimations().some(a => a.constructor === Animation && a.playState === 'running'); }, null, { timeout: 12000 }).catch(() => {});
      return r;
    };
  }
  return page;
};
