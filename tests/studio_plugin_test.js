// Northstar Code: the `studio_job` tool (desktop\tools\northstar-studio.js) files a Studio job with the gateway, tags it
// with the chat's id and tells the model to end its turn. No desktop, no GPU:   node tests\studio_plugin_test.js
const path = require('path');
const { pathToFileURL } = require('url');
const file = pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', 'northstar-studio.js')).href;
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };

(async () => {
  const m = await import(file);
  let tool = null, hook = null;
  await m.default.setup({ tool: { transform: async (f) => f({ add: (t) => { tool = t; } }), hook: async (name, f) => { if (name === 'execute.before') hook = f; } } });
  check('registers studio_job', tool && tool.name === 'studio_job' && tool.input.required.join() === 'mode,prompt,note');
  const e = { tool: 'studio_job', sessionID: 'ses_abc123', input: { mode: 'image' } };
  await hook(e);
  check('the call hook adds the chat id', e.input._session === 'ses_abc123' && e.input.mode === 'image');
  const other = { tool: 'shell', sessionID: 'ses_x', input: { command: 'dir' } };
  await hook(other);
  check('other tools untouched', other.input._session === undefined);
  const calls = [];
  const fake = (status, body) => async (url, o) => { calls.push({ url, o }); return { status, ok: status < 300, json: async () => body }; };
  let r = await m.queue({ mode: 'music', prompt: 'lofi', note: 'rename it', options: { duration: 30 } }, 'ses_abc123', fake(200, { id: 'aj_1', ahead: 0 }));
  const sent = JSON.parse(calls[0].o.body);
  check('posts the job to the gateway', calls[0].url === 'http://127.0.0.1:1240/gw/agent/job' && sent.session === 'ses_abc123' && sent.mode === 'music' && sent.note === 'rename it' && sent.options.duration === 30);
  check('tells the model to end its turn', /Queued\. End your turn now/.test(r));
  check('says how many are ahead', /2 jobs ahead/.test(await m.queue({ mode: 'image', prompt: 'x', note: '' }, 'ses_a1b2c3', fake(200, { ahead: 2 }))));
  check('switch off: says so', /turned off Studio jobs/.test(await m.queue({ mode: 'image', prompt: 'x' }, 'ses_a1b2c3', fake(403, {}))));
  check('passes the gateway\'s reason on', /prompt is empty/.test(await m.queue({ mode: 'image' }, 'ses_a1b2c3', fake(400, { error: 'prompt is empty.' }))));
  const n = calls.length;
  check('no chat id: nothing sent', /could not tell which chat/.test(await m.queue({ mode: 'image', prompt: 'x' }, '', fake(200, {}))) && calls.length === n);
  check('gateway down: says so', /Could not reach Northstar/.test(await m.queue({ mode: 'image', prompt: 'x' }, 'ses_a1b2c3', async () => { throw new Error('refused'); })));
  console.log(fails ? `studio_plugin_test: ${fails} FAILED` : 'studio_plugin_test: all passed');
  process.exit(fails ? 1 : 0);
})();
