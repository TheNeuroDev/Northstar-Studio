// Northstar Code: the loop breaker. Stops the agent from reading the same files over and over without changing anything.
// OpenCode 2 plugin, installed into the system config's plugins folder by mode.ps1 Sync-OcPlugins (setting 'loopguard').
//
// Why: when a job needs more code than the model's context holds, OpenCode compacts the chat, the file text is gone, the
// agent reads it all again to be able to edit, and the chat fills up again before the first edit. That can go on for hours.
// Per chat, since the last file change, this counts how often each part of a file was read, and the compactions:
//   1. A big read of something already read 'reads' times is refused, with advice. Short sections go through, so the
//      agent can still get the exact lines it needs for an edit.
//   2. If it is still re-reading after 'compactions' compactions without a file change, it is told once (a short section is
//      refused then too). If it goes on after one more compaction, the run is stopped, the chat says why, and the user gets
//      a ping (if they turned those on).
// Any file change starts the count again. The limits are the user's (Code > Settings), in northstar-loop.json.
import { readFile } from 'node:fs/promises';

const GATEWAY = 'http://127.0.0.1:1240';   // the gateway's fixed port (gateway.ps1 $Port)
const DEFAULTS = { reads: 3, compactions: 3 };
const CHANGES = ['edit', 'write', 'patch', 'apply_patch'];
const BLOCK = 50, PAGE = 2000;             // reads are counted per 50 lines; a read without a limit returns up to 2000
const SECTION = 200;                       // a read this short is never refused
// Shell commands that write files count as a change too, a plain "git status" does not.
const SHELL_WRITES = /\b(Set-Content|Add-Content|Out-File|New-Item|Copy-Item|Move-Item|Remove-Item|Rename-Item|WriteAllText)\b|\bgit\s+(-C\s+\S+\s+)?(commit|apply|merge|checkout|switch|restore|stash|cherry-pick|rebase|pull)\b|(^|[^\d>&-])>{1,2}\s*[^&\s]/i;

export async function limits(url = new URL('../northstar-loop.json', import.meta.url)) {
  let d = {}; try { d = JSON.parse(await readFile(url, 'utf8')); } catch {}
  const pick = (k) => (Number.isInteger(d[k]) && d[k] > 0 ? d[k] : DEFAULTS[k]);
  return { reads: pick('reads'), compactions: pick('compactions') };
}

export function changesFiles(tool, input) {
  return CHANGES.includes(tool) || (tool === 'shell' && SHELL_WRITES.test(String((input && input.command) || '')));
}

const REFUSED = (path, n) =>
  `Northstar refused this read: you have already read this part of ${path} ${n} times and changed no file since. ` +
  'Reading it all again will only fill your context until the chat is compacted and the text is lost again. Do this instead: ' +
  'pick the ONE next change, search for the exact place, read only that section (offset and a limit of 200 lines or less), and edit it right away. ' +
  'If the job has several parts, hand one part to a subagent. If you can\'t go on, tell the user what is in the way.';
const STOPPED = (n) =>
  `Northstar stopped this run: the chat was compacted ${n} times while you kept reading the same files, and no file was changed. ` +
  'Don\'t start reading everything again. When the user writes, tell them plainly that you were going in circles, then do one small part: ' +
  'find the exact place, read only that section, edit it.';
const PING = 'I was going in circles (reading the same files without changing anything), so Northstar stopped me. Open the chat to carry on with a smaller step.';

// One chat's counts since its last file change.
export class Watch {
  constructor() { this.reset(); }
  reset() { this.seen = new Map(); this.compactions = 0; this.warnedAt = null; }
  // Counts a read; returns how often this whole range was read before.
  read(path, offset, limit) {
    const key = String(path).replace(/\\/g, '/').toLowerCase();
    const from = Math.max(1, Number(offset) || 1), n = Math.max(1, Number(limit) || PAGE);
    if (!this.seen.has(key)) this.seen.set(key, new Map());
    const blocks = this.seen.get(key);
    let before = Infinity;
    for (let b = Math.floor((from - 1) / BLOCK); b <= Math.floor((from + n - 2) / BLOCK); b++) {
      const c = blocks.get(b) || 0;
      before = Math.min(before, c); blocks.set(b, c + 1);
    }
    return before;
  }
}

async function ping(fetchImpl) {
  try { await fetchImpl(GATEWAY + '/gw/notify/send', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ text: PING }) }); } catch {}   // pings off or gateway down: the chat still says it
}

export default {
  id: 'northstar-loop',
  async setup(ctx, { getLimits = limits, fetchImpl = (...a) => fetch(...a) } = {}) {
    const chats = new Map();
    const watch = (id) => { if (!chats.has(id)) chats.set(id, new Watch()); return chats.get(id); };

    await ctx.session.hook('compaction', async (e) => { watch(e.sessionID).compactions++; });
    await ctx.tool.hook('execute.after', async (e) => {
      if (e.status === 'completed' && changesFiles(e.tool, e.input)) watch(e.sessionID).reset();
    });
    await ctx.tool.hook('execute.before', async (e) => {
      if (e.tool !== 'read' || !e.input || !e.input.path) return;
      const w = watch(e.sessionID), max = await getLimits();
      const before = w.read(e.input.path, e.input.offset, e.input.limit);
      if (before < max.reads) return;
      const short = Number(e.input.limit) <= SECTION, late = w.compactions >= max.compactions;
      if (late && w.warnedAt !== null && w.compactions > w.warnedAt) {
        const n = w.compactions;
        w.reset();   // the next run starts with a clean count
        // Not awaited: the interrupt waits for this very call to end.
        Promise.resolve(ctx.session.interrupt({ sessionID: e.sessionID }))
          .then(() => ctx.session.synthetic({ sessionID: e.sessionID, text: STOPPED(n), description: 'Northstar stopped a loop: the same files were read again and again and nothing was changed', resume: false }))
          .catch(() => {});
        ping(fetchImpl);
        throw new Error(STOPPED(n));
      }
      if (short && !(late && w.warnedAt === null)) return;
      if (w.warnedAt === null) w.warnedAt = w.compactions;
      throw new Error(REFUSED(e.input.path, before));
    });
  },
};
