// A page test's fixed wait ("400 ms after a press") is too short on a busy machine. require('./settle')(page) makes every
// page.waitForTimeout(ms) of that page go on until the answers it asked the gateway for are in and drawn (8 s at most).
// page.brief(ms) is the plain wait, for looking at what shows only while an answer is still coming.
module.exports = page => {
  const open = new Map(), wait = page.waitForTimeout.bind(page), done = r => open.delete(r);
  page.on('request', r => { if (/\/(gw|llm|sdcpp)\//.test(r.url())) open.set(r, Date.now()); }); page.on('requestfinished', done); page.on('requestfailed', done);
  page.brief = wait;
  page.waitForTimeout = async ms => {
    await wait(ms); const end = Date.now() + 8000;
    for (let still = 0; still < 3 && Date.now() < end;) { await wait(40); still = [...open.values()].some(t => Date.now() - t < 5000) ? 0 : still + 1; }   // older than 5 s: a stream, not an answer
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))).catch(() => {});
  };
};
