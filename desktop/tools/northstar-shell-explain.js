// Northstar Code: every shell command comes with plain words the user can read before it runs.
// OpenCode 2 plugin, loaded from the system config's plugins folder (%ProgramData%\opencode\plugins, written by
// mode.ps1 Sync-OpenCodeConfig and locked to administrators, so a project can't swap it out).
//
// Why a plugin and not only the house rule: a local model with thinking on often explains the command inside its
// thinking (hidden on the page) and calls the shell tool with no visible reply, so the user only got the
// approve/deny card, which shows only the command. So the only place plain words can show is the model's reply text,
// written in the same step before the call. This hook refuses a shell call that has none; the model gets the reason
// back and tries again with the words. It runs before OpenCode asks the user, so no card shows for a refused call.
const SHELL = 'shell';     // OpenCode 2's shell tool id (PowerShell on Windows)
const MIN_CHARS = 20;      // a real sentence, not "Running:" or the command alone
const WAIT_MS = 3000;      // the step's message can be stored a moment after the call starts

const REFUSED =
  'Northstar refused this shell command: it came with no explanation the user can see. ' +
  'First write, as normal reply text (not only in your thinking), one or two plain sentences: what the command does, ' +
  'what it changes on their PC, and whether it uses the internet. Then call the shell tool again with the same command.';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The visible reply text written in this step after the previous tool call and before this one ('' when none).
// null = the call isn't in the message yet.
export function wordsBefore(content, callID) {
  const i = content.findIndex((p) => p.type === 'tool' && p.id === callID);
  if (i < 0) return null;
  let words = '';
  for (let j = i - 1; j >= 0 && content[j].type !== 'tool'; j--) {
    const p = content[j];
    if (p.type === 'text' && p.text) words = p.text + ' ' + words;
  }
  return words.trim();
}

export function explained(words, command) {
  if (!words) return false;
  const plain = words.replace(/```[\s\S]*?```/g, ' ').replace(/`[^`]*`/g, ' ');   // code doesn't count as plain words
  const letters = (plain.match(/\p{L}/gu) || []).length;
  return letters >= MIN_CHARS && plain.trim() !== String(command || '').trim();
}

async function findWords(ctx, e) {
  const until = Date.now() + WAIT_MS;
  for (;;) {
    const msgs = await ctx.session.context({ sessionID: e.sessionID });
    const m = (msgs || []).find((x) => x.id === e.messageID);
    const w = m ? wordsBefore(m.content || [], e.id) : null;
    if (w !== null || Date.now() > until) return w;
    await sleep(150);
  }
}

export default {
  id: 'northstar-shell-explain',
  async setup(ctx) {
    await ctx.tool.hook('execute.before', async (e) => {
      if (e.tool !== SHELL) return;
      let words;
      try { words = await findWords(ctx, e); }
      catch { throw new Error('Northstar could not check this shell command for its explanation, so it did not run. Try again.'); }
      if (!explained(words, e.input && e.input.command)) throw new Error(REFUSED);
    });
  },
};
