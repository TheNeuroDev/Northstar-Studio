// Northstar Code: the shell-explanation plugin (desktop\tools\northstar-shell-explain.js) lets a shell command run only
// when the model wrote plain words the user can see, in the same step, right before it. No desktop, no GPU:
//   node tests\shell_explain_test.js
const path = require('path');
const { pathToFileURL } = require('url');
const file = pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', 'northstar-shell-explain.js')).href;
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };
// OpenCode 2 shapes: session.context() gives messages with a `content` list of parts.
const text = (t) => ({ type: 'text', text: t });
const tool = (id, name = 'shell') => ({ type: 'tool', id, name });
const msg = (...content) => ({ id: 'm1', role: 'assistant', content });

(async () => {
  const m = await import(file);
  // A fake OpenCode: records the hook, answers session.context() from `get`.
  const load = async (get) => {
    let hook = null;
    await m.default.setup({ tool: { hook: async (n, f) => { if (n === 'execute.before') hook = f; } }, session: { context: async () => get() } });
    return hook;
  };
  check('loads as an OpenCode 2 plugin', m.default.id === 'northstar-shell-explain' && typeof (await load(() => [])) === 'function');

  const run = async (msgs, id, command = 'Get-Date', t = 'shell') => {
    const h = await load(() => msgs);
    try { await h({ tool: t, sessionID: 's', messageID: 'm1', id, input: { command } }); return 'ran'; }
    catch (e) { return e.message; }
  };
  const plain = 'This shows today\'s date and time. It changes nothing on your PC and does not use the internet.';

  check('explained command runs', await run([msg(text(plain), tool('c1'))], 'c1') === 'ran');
  check('thinking only (the reported bug) is refused',
    /refused/.test(await run([msg({ type: 'reasoning', text: plain }, tool('c1'))], 'c1')));
  check('no text at all is refused', /refused/.test(await run([msg(tool('c1'))], 'c1')));
  check('the command alone is not an explanation', /refused/.test(await run([msg(text('`Get-Date`'), tool('c1'))], 'c1')));
  check('a code block is not an explanation', /refused/.test(await run([msg(text('```\nGet-Date\n```'), tool('c1'))], 'c1')));
  check('a too-short word is not an explanation', /refused/.test(await run([msg(text('Running:'), tool('c1'))], 'c1')));
  check('second command needs its own words', /refused/.test(await run([msg(text(plain), tool('c1'), tool('c2'))], 'c2')));
  check('words after the first command count for the second',
    await run([msg(text(plain), tool('c1'), text(plain), tool('c2'))], 'c2') === 'ran');
  check('words in another message do not count',
    /refused/.test(await run([{ id: 'm0', content: [text(plain)] }, msg(tool('c1'))], 'c1')));
  check('other tools are left alone', await run([msg(tool('c1', 'read'))], 'c1', '', 'read') === 'ran');
  check('a call that cannot be found is refused (fails closed)', /refused/.test(await run([msg(text(plain), tool('x'))], 'c1')));

  // The step's message can be stored a moment after the call starts.
  let calls = 0;
  const hl = await load(() => (++calls < 3 ? [] : [msg(text(plain), tool('c1'))]));
  let r = 'ran';
  try { await hl({ tool: 'shell', sessionID: 's', messageID: 'm1', id: 'c1', input: { command: 'Get-Date' } }); } catch (e) { r = e.message; }
  check('message not stored yet: waits for it, then runs', r === 'ran' && calls >= 3);

  const hb = await load(() => { throw new Error('down'); });
  let out = 'ran';
  try { await hb({ tool: 'shell', sessionID: 's', messageID: 'm1', id: 'c1', input: { command: 'x' } }); } catch (e) { out = e.message; }
  check('if the check itself fails, the command does not run', /could not check/.test(out));

  console.log(fails ? `FAILED (${fails})` : 'PASSED'); process.exit(fails ? 1 : 0);
})();
