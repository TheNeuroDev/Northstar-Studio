// Northstar Code: the loop breaker (desktop\tools\northstar-loop.js) refuses big re-reads, stops a chat that keeps
// compacting without changing a file, and leaves normal work alone. No desktop, no GPU:   node tests\loop_plugin_test.js
const fs = require('fs'), os = require('os'), path = require('path');
const { pathToFileURL } = require('url');
const file = pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', 'northstar-loop.js')).href;
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };

(async () => {
  const m = await import(file);
  // A fake OpenCode: keeps the hooks and records what the plugin asks for.
  const start = async (max = { reads: 3, compactions: 3 }) => {
    const h = {}, log = [];
    await m.default.setup({
      tool: { hook: async (n, f) => { h[n] = f; } },
      session: { hook: async (n, f) => { h[n] = f; }, interrupt: async (a) => { log.push(['interrupt', a]); }, synthetic: async (a) => { log.push(['synthetic', a]); } },
    }, { getLimits: async () => max, fetchImpl: async (u, o) => { log.push(['ping', u, o]); } });
    const s = 'ses_a';
    return {
      log,
      read: async (p, offset, limit, sessionID = s) => { try { await h['execute.before']({ tool: 'read', sessionID, input: { path: p, offset, limit } }); return 'ran'; } catch (e) { return e.message; } },
      done: (tool, input = {}, status = 'completed') => h['execute.after']({ tool, input, status, sessionID: s }),
      compact: () => h.compaction({ sessionID: s }),
    };
  };

  let c = await start();
  const r = []; for (let i = 0; i < 4; i++) r.push(await c.read('C:\\p\\a.js'));
  check('three whole reads run, the fourth is refused', r.slice(0, 3).every(x => x === 'ran') && /refused this read/.test(r[3]));
  check('the same file with other slashes and case counts as the same', /refused/.test(await c.read('c:/P/a.js')));
  check('a short section still goes through', await c.read('C:\\p\\a.js', 100, 120) === 'ran');
  check('another file is not affected', await c.read('C:\\p\\b.js') === 'ran');
  check('another chat has its own count', await c.read('C:\\p\\a.js', undefined, undefined, 'ses_b') === 'ran');
  await c.done('edit', {}, 'error');
  check('a failed edit does not count as a change', /refused/.test(await c.read('C:\\p\\a.js')));
  await c.done('edit');
  check('after an edit it may read again', await c.read('C:\\p\\a.js') === 'ran');

  c = await start();
  let ok = true; for (let i = 0; i < 12; i++) ok = ok && await c.read('big.js', i * 300 + 1, 300) === 'ran';
  check('reading a big file in parts is not a repeat', ok);

  c = await start();
  for (let i = 0; i < 4; i++) { await c.compact(); for (const f of ['a', 'b', 'c']) ok = ok && await c.read(f + i + '.js') === 'ran'; }
  check('long research over many files is left alone, compactions or not', ok && !c.log.length);

  c = await start();
  for (let i = 0; i < 3; i++) { await c.read('a.js', 1, 100); await c.compact(); }
  check('re-reading after three compactions without a change: told first', /refused/.test(await c.read('a.js', 1, 100)) && !c.log.length);
  check('the advice works: the short section goes through after it', await c.read('a.js', 1, 100) === 'ran');
  await c.compact();
  const stop = await c.read('a.js', 1, 100);
  await new Promise(x => setTimeout(x, 10));
  check('still at it after one more compaction: the run is stopped', /stopped this run/.test(stop) && c.log.some(x => x[0] === 'interrupt' && x[1].sessionID === 'ses_a'));
  const note = c.log.find(x => x[0] === 'synthetic');
  check('the chat says why, without starting the agent again', note && note[1].resume === false && /no file was changed/.test(note[1].text));
  check('the user gets a ping', c.log.some(x => x[0] === 'ping' && /\/gw\/notify\/send$/.test(x[1])));
  check('the next run starts with a clean count', await c.read('a.js', 1, 100) === 'ran');

  c = await start();
  for (let i = 0; i < 6; i++) { await c.read('a.js', 1, 100); await c.compact(); await c.done('edit'); }
  check('compactions with changes in between never stop it', !c.log.length);

  c = await start({ reads: 1, compactions: 9 });
  await c.read('a.js');
  check('the user\'s own limit is used', /already read this part of a.js 1 times/.test(await c.read('a.js')));

  const sh = (command) => m.changesFiles('shell', { command });
  check('shell: looking is not a change', !sh('git -C C:\\p status --short; git log -3') && !sh('Get-Content a.txt 2>&1') && !sh('Get-ChildItem | Where-Object { $_.Length -gt 5 }'));
  check('shell: writing is a change', sh('git -C C:\\p commit -m "x"') && sh('Set-Content a.txt hi') && sh('echo hi > a.txt'));

  const f = path.join(os.tmpdir(), `northstar-loop-test-${process.pid}.json`);
  try {
    const u = pathToFileURL(f);
    check('no settings file: the defaults', JSON.stringify(await m.limits(u)) === '{"reads":3,"compactions":3}');
    fs.writeFileSync(f, '{"reads":5,"compactions":"x"}');
    check('settings file read, a bad value falls back', JSON.stringify(await m.limits(u)) === '{"reads":5,"compactions":3}');
  } finally { try { fs.unlinkSync(f); } catch {} }

  console.log(fails ? `loop_plugin_test: ${fails} FAILED` : 'loop_plugin_test: all passed');
  process.exit(fails ? 1 : 0);
})();
