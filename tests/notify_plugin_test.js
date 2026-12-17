// Northstar Code: the `notify` tool (desktop\tools\northstar-notify.js) sends a ping through the gateway and tells the
// model plainly when it can't. No desktop, no GPU:   node tests\notify_plugin_test.js
const path = require('path');
const { pathToFileURL } = require('url');
const file = pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', 'northstar-notify.js')).href;
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };

(async () => {
  const m = await import(file);
  let tool = null;
  await m.default.setup({ tool: { transform: async (f) => f({ add: (t) => { tool = t; } }) } });
  check('registers the notify tool', tool && tool.name === 'notify' && tool.input.required[0] === 'text' && typeof tool.execute === 'function');
  const calls = [];
  const fake = (status, body) => async (url, o) => { calls.push({ url, o }); return { status, ok: status < 300, json: async () => body }; };
  let r = await m.send('  build   done ', fake(200, {}));
  check('sends the trimmed text to the gateway', /Ping sent/.test(r) && calls[0].url === 'http://127.0.0.1:1240/gw/notify/send' && JSON.parse(calls[0].o.body).text === 'build done');
  check('pings off: tells the model to say it instead', /turned off pings from the agent/.test(await m.send('x', fake(403, {}))));
  check('passes the gateway\'s reason on', /HTTP 500|boom/.test(await m.send('x', fake(500, { error: 'boom' }))));
  const n = calls.length;
  check('empty text not sent', /Nothing to send/.test(await m.send('  ', fake(200, {}))) && calls.length === n);
  await m.send('a'.repeat(900), fake(200, {}));
  check('long text cut to 500', JSON.parse(calls[calls.length - 1].o.body).text.length === 500);
  check('gateway down: says so', /Could not reach Northstar/.test(await m.send('x', async () => { throw new Error('refused'); })));
  console.log(fails ? `notify_plugin_test: ${fails} FAILED` : 'notify_plugin_test: all passed');
  process.exit(fails ? 1 : 0);
})();
