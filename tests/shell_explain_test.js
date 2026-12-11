// Northstar Code: the shell-explanation plugin (desktop\tools\northstar-shell-explain.js) lets a shell command run only
// when the model wrote plain words the user can see, in the same step, right before it. No desktop, no GPU:
//   node tests\shell_explain_test.js
const path = require('path');
const { pathToFileURL } = require('url');
const file = pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', 'northstar-shell-explain.js')).href;
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };
const text = (t, extra) => ({ type: 'text', text: t, time: { start: 1, end: 2 }, ...extra });
const tool = (callID, t = 'bash') => ({ type: 'tool', tool: t, callID });
const step = (...parts) => ({ info: { role: 'assistant' }, parts: [{ type: 'step-start' }, ...parts] });
const fake = (msgs) => ({ session: { messages: async () => ({ data: msgs }) } });

(async () => {
  const m = await import(file);
  const hooks = await m.default.server({ client: null });
  check('loads as an OpenCode v1 plugin', m.default.id === 'northstar-shell-explain' && typeof hooks['tool.execute.before'] === 'function');

  const run = async (msgs, callID, command = 'Get-Date', t = 'bash') => {
    const h = await m.default.server({ client: fake(msgs) });
    try { await h['tool.execute.before']({ tool: t, sessionID: 's', callID }, { args: { command } }); return 'ran'; }
    catch (e) { return e.message; }
  };
  const plain = 'This shows today\'s date and time. It changes nothing on your PC and does not use the internet.';

  check('explained command runs', await run([step(text(plain), tool('c1'))], 'c1') === 'ran');
  check('thinking only (the reported bug) is refused',
    /refused/.test(await run([step({ type: 'reasoning', text: plain }, tool('c1'))], 'c1')));
  check('no text at all is refused', /refused/.test(await run([step(tool('c1'))], 'c1')));
  check('the command alone is not an explanation', /refused/.test(await run([step(text('`Get-Date`'), tool('c1'))], 'c1')));
  check('a code block is not an explanation', /refused/.test(await run([step(text('```\nGet-Date\n```'), tool('c1'))], 'c1')));
  check('a too-short word is not an explanation', /refused/.test(await run([step(text('Running:'), tool('c1'))], 'c1')));
  check('synthetic text does not count', /refused/.test(await run([step(text(plain, { synthetic: true }), tool('c1'))], 'c1')));
  check('second command needs its own words',
    /refused/.test(await run([step(text(plain), tool('c1'), tool('c2'))], 'c2')));
  check('words after the first command count for the second',
    await run([step(text(plain), tool('c1'), text(plain), tool('c2'))], 'c2') === 'ran');
  check('words from an earlier step do not count',
    /refused/.test(await run([step(text(plain), tool('c0', 'read')), step(tool('c1'))], 'c1')));
  check('other tools are left alone', await run([step(tool('c1', 'read'))], 'c1', '', 'read') === 'ran');
  check('a call that cannot be found is refused (fails closed)', /refused/.test(await run([step(text(plain), tool('x'))], 'c1')));

  // OpenCode stores the words only when the text ends, which can be just after the call starts (seen live 2026-12-11).
  let calls = 0;
  const late = { session: { messages: async () => {
    calls++;
    return { data: [calls < 3 ? step({ type: 'text', text: '', time: { start: 1 } }, tool('c1')) : step(text(plain), tool('c1'))] };
  } } };
  const hl = await m.default.server({ client: late });
  let r = 'ran';
  try { await hl['tool.execute.before']({ tool: 'bash', sessionID: 's', callID: 'c1' }, { args: { command: 'Get-Date' } }); } catch (e) { r = e.message; }
  check('words still being stored: waits for them, then runs', r === 'ran' && calls >= 3);

  const broken = { session: { messages: async () => { throw new Error('down'); } } };
  const hb = await m.default.server({ client: broken });
  let msg = 'ran';
  try { await hb['tool.execute.before']({ tool: 'bash', sessionID: 's', callID: 'c1' }, { args: { command: 'x' } }); } catch (e) { msg = e.message; }
  check('if the check itself fails, the command does not run', /could not check/.test(msg));

  console.log(fails ? `FAILED (${fails})` : 'PASSED'); process.exit(fails ? 1 : 0);
})();
