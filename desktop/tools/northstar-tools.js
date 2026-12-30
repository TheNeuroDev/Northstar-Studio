// Northstar Code: keeps the add-ons' tools the model sees by itself within a share of its context.
// OpenCode 2 plugin, installed into the system config's plugins folder by mode.ps1 Sync-OcPlugins.
//
// Each add-on (MCP server) is set to show its tools to the model (codemode off, Build-OcMcp in llm-config.ps1). Every
// tool shown goes out with every message, so a server with many tools could fill a small context. One whose tools take
// more than the user's limit (Code > Settings > Add-ons, 5% of the context by default) goes back behind OpenCode's own
// search: the model still finds and uses those tools, it just has to look for them. Permissions don't change either way.
// Limit, server names and where to note the sizes: northstar-tools.json next to the plugins folder (Write-OcToolLimit in
// mode.ps1), read again before each message, so another model's context counts from the next message on.
import { readFileSync, writeFileSync } from 'node:fs';

const FILE = new URL('../northstar-tools.json', import.meta.url);

// About how many tokens a tool takes in each request: tool lists run at about 3.5 characters a token.
export const tokens = (t) => Math.ceil(JSON.stringify({ type: 'function', function: { name: t.id, description: t.description, parameters: t.input } }).length / 3.5);

function limits(file) {
  try { const d = JSON.parse(readFileSync(file, 'utf8')); if (Number.isFinite(d.limit) && Array.isArray(d.servers)) return d; } catch {}
  return null;   // no readable limit: leave everything as it is
}

export default {
  id: 'northstar-tools',
  async setup(ctx, { file = FILE } = {}) {
    let used = '', noted = '';
    await ctx.tool.transform((editor) => {
      const d = limits(file); used = JSON.stringify(d);
      if (!d) return;
      const sizes = {};
      for (const name of d.servers) {
        const own = editor.list().filter((t) => t.options && t.options.namespace === name);
        if (!own.length) continue;   // off, not connected (yet), or without tools
        const n = own.reduce((sum, t) => sum + tokens(t), 0), shown = n <= d.limit;
        if (!shown) for (const t of own) editor.update(t.id, (x) => { x.options = { ...x.options, codemode: true }; });
        sizes[name] = { tools: own.length, tokens: n, shown };
      }
      const text = JSON.stringify(sizes);
      if (text === noted || !d.report) return;
      noted = text;
      try { writeFileSync(d.report, text); } catch {}   // only the settings page's note is missing then
    });
    await ctx.session.hook('context', async () => { if (JSON.stringify(limits(file)) !== used) await ctx.tool.reload(); });
  },
};
