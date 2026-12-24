// Northstar Code: the `remember` tool (desktop\tools\northstar-memory.js) saves a note through the gateway and tells the
// model plainly when it can't. No desktop, no GPU:   node tests\memory_plugin_test.js
const path = require('path');
const { pathToFileURL } = require('url');
const file = pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', 'northstar-memory.js')).href;
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };

(async () => {
  const m = await import(file);
  let tool = null;
  await m.default.setup({ tool: { transform: async (f) => f({ add: (t) => { tool = t; } }) } });
  check('registers the remember tool', tool && tool.name === 'remember' && tool.input.required[0] === 'text' && typeof tool.execute === 'function');

  const calls = [];
  const fake = (status, body) => async (url, o) => { calls.push({ url, o }); return { status, ok: status < 300, json: async () => body }; };
  let r = await m.save('  likes   short answers ', fake(200, { item: { id: 'm_1' } }));
  check('saves the trimmed note to the gateway', r === 'Saved to memory: likes short answers' && calls[0].url === 'http://127.0.0.1:1240/gw/memory/add' && JSON.parse(calls[0].o.body).text === 'likes short answers');
  check('a note goes under Other unless the model names a topic', JSON.parse(calls[0].o.body).topic === 'other');
  await m.save('builds a robot arm', fake(200, { item: { id: 'm_2' } }), 'projects');
  await m.save('x', fake(200, { item: { id: 'm_3' } }), 'secrets');
  check('a named topic is sent; an unknown one becomes Other', JSON.parse(calls[1].o.body).topic === 'projects' && JSON.parse(calls[2].o.body).topic === 'other');
  check('the tool offers the four topics', JSON.stringify(tool.input.properties.topic.enum) === '["about","prefs","projects","other"]');
  calls.length = 1;
  r = await m.save('x', fake(403, { error: 'Not allowed from the Code agent.' }));
  check('auto-save off: tells the model to tell the user', /turned off saving memories automatically/.test(r));
  r = await m.save('x', fake(400, { error: 'Memory is full (200 notes). Delete some first.' }));
  check('passes the gateway\'s reason on', /Memory is full/.test(r));
  const n = calls.length;
  check('empty note not sent', /Nothing to remember/.test(await m.save('   ', fake(200, {}))) && calls.length === n);
  check('too long not sent', /Too long/.test(await m.save('a'.repeat(1001), fake(200, {}))) && calls.length === n);
  r = await m.save('x', async () => { throw new Error('connection refused'); });
  check('gateway down: says so', /Could not reach Northstar/.test(r));
  console.log(fails ? `memory_plugin_test: ${fails} FAILED` : 'memory_plugin_test: all passed');
  process.exit(fails ? 1 : 0);
})();
