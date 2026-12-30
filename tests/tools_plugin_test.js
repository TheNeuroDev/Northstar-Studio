// Northstar Code: which tools the model sees by itself. OpenCode 2 keeps a tool out of the model's list (it has to search
// for it) unless its codemode is off: Northstar's own five tools set that, mode.ps1 sets it for each add-on, and
// desktop\tools\northstar-tools.js puts an add-on back behind the search when its tools take more of the context than
// the user's limit, and notes the sizes for Code > Settings. No desktop, no GPU: node tests\tools_plugin_test.js
const fs = require('fs'), os = require('os'), path = require('path');
const { pathToFileURL } = require('url');
const plugin = name => import(pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', name)).href);
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };
// OpenCode's tool registry, as far as the plugins use it: transforms run again, in order, at each reload.
function registry() {
  const runs = [], hooks = {}; let tools = new Map(), reloads = 0;
  const id = t => (t.options && t.options.namespace ? t.options.namespace + '_' : '') + t.name;
  const editor = { add: t => tools.set(id(t), { ...t, id: id(t) }), list: () => [...tools.values()], get: k => tools.get(k), remove: k => tools.delete(k),
    update: (k, f) => { const t = tools.get(k); if (t) { const c = { ...t }; f(c); tools.set(k, c); } } };
  const build = () => { tools = new Map(); for (const f of runs) f(editor); };
  return { get tools() { return tools; }, get reloads() { return reloads; }, hooks, build,
    ctx: { tool: { transform: async f => { runs.push(f); build(); }, hook: async () => {}, reload: async () => { reloads++; build(); } }, session: { hook: async (n, f) => { hooks[n] = f; } } } };
}
const addon = (server, n, len, direct = true) => ({ setup: async ctx => ctx.tool.transform(e => { for (let i = 0; i < n; i++) e.add({ name: 'tool' + i, description: 'd'.repeat(len), input: { type: 'object', properties: {} }, options: { namespace: server, codemode: direct ? false : true } }); }) });
const seen = r => [...r.tools.values()].filter(t => t.options && t.options.codemode === false).map(t => t.id);

(async () => {
  { const r = registry(); for (const f of ['memory', 'notify', 'studio', 'search']) await (await plugin(`northstar-${f}.js`)).default.setup(r.ctx);
    check(`the model sees Northstar's own five tools (${seen(r).join(', ')})`, seen(r).sort().join() === 'notify,remember,studio_job,web_fetch,web_search'); }

  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ns-tools-')), cfg = path.join(dir, 'northstar-tools.json'), report = path.join(dir, 'report.json');
  const set = o => fs.writeFileSync(cfg, JSON.stringify({ limit: 1000, servers: ['small', 'big', 'gone'], report, ...o }));
  const read = () => JSON.parse(fs.readFileSync(report, 'utf8'));
  const { default: tools } = await plugin('northstar-tools.js'), url = pathToFileURL(cfg);
  { set({}); const r = registry(); await addon('small', 2, 100).setup(r.ctx); await addon('big', 10, 900).setup(r.ctx); await addon('other', 10, 900).setup(r.ctx);
    await tools.setup(r.ctx, { file: url });
    check('a small add-on stays in the list, one over the limit is searched instead', seen(r).filter(x => /^(small|big)/.test(x)).join() === 'small_tool0,small_tool1' && r.tools.size === 22);
    check('tools that are not from an add-on are left alone', seen(r).filter(x => x.startsWith('other')).length === 10);
    const p = read(); check(`the sizes are noted (${JSON.stringify(p)})`, p.small.tools === 2 && p.small.shown === true && p.small.tokens > 50 && p.small.tokens < 200 && p.big.tools === 10 && p.big.shown === false && p.big.tokens > 2500 && !p.other && !p.gone);
    set({ limit: 5000 }); await r.hooks.context({}); check('a bigger context: the next message brings the big one back, without a restart', r.reloads === 1 && seen(r).some(x => x.startsWith('big')) && read().big.shown === true);
    await r.hooks.context({}); check('nothing changed: nothing rebuilt', r.reloads === 1);
    set({ limit: 0 }); await r.hooks.context({}); check('limit 0: every add-on is searched', !seen(r).some(x => /^(small|big)/.test(x))); }
  { fs.writeFileSync(cfg, 'not json'); const r = registry(); await addon('small', 2, 100).setup(r.ctx); await tools.setup(r.ctx, { file: url });
    check('no readable limit: nothing is touched', seen(r).length === 2); }
  { set({ report: path.join(dir, 'no', 'such', 'folder', 'x.json') }); const r = registry(); await addon('big', 10, 900).setup(r.ctx); await tools.setup(r.ctx, { file: url });
    check('a report that cannot be written changes nothing for the agent', !seen(r).length); }
  fs.rmSync(dir, { recursive: true, force: true });
  console.log(fails ? `tools_plugin_test: ${fails} FAILED` : 'tools_plugin_test: all passed'); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
