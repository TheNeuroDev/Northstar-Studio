// Northstar Code: every shell command comes with plain words the user can read before it runs.
// OpenCode plugin (loaded from the global config folder's plugins\, put there by mode.ps1 Sync-OpenCodeConfig).
//
// Why a plugin and not only the house rule in AGENTS.md: a local model with thinking on often explains the command
// inside its thinking (hidden on the page) and calls the shell tool with no visible reply, so the user only got the
// approve/deny card. OpenCode's shell tool has no description field and its approve/deny card shows only the command.
// So the only place plain words can show is the model's reply text, written in the same step before the call.
// This hook refuses a shell call that has none; the model gets the reason back and tries again with the words.
const SHELL = 'bash';      // OpenCode's shell tool id (also for PowerShell/cmd on Windows)
const MIN_CHARS = 20;      // a real sentence, not "Running:" or the command alone
const WAIT_MS = 10000;     // the call can run before OpenCode has stored the words written just before it (see findWords)

const REFUSED =
  'Northstar refused this shell command: it came with no explanation the user can see. ' +
  'First write, as normal reply text (not only in your thinking), one or two plain sentences: what the command does, ' +
  'what it changes on their PC, and whether it uses the internet. Then call the shell tool again with the same command.';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The visible reply text written in this step after the previous tool call and before this one ('' when none).
// null = not known yet: the call isn't stored yet, or a text part before it is still being written (no time.end).
export function wordsBefore(parts, callID) {
  const i = parts.findIndex((p) => p.type === 'tool' && p.callID === callID);
  if (i < 0) return null;
  let words = '';
  for (let j = i - 1; j >= 0 && parts[j].type !== 'tool'; j--) {
    const p = parts[j];
    if (p.type !== 'text' || p.synthetic || p.ignored) continue;
    if (!(p.time && p.time.end)) return null;
    if (p.text) words = p.text + ' ' + words;
  }
  return words.trim();
}

export function explained(words, command) {
  if (!words) return false;
  const plain = words.replace(/```[\s\S]*?```/g, ' ').replace(/`[^`]*`/g, ' ');   // code doesn't count as plain words
  const letters = (plain.match(/\p{L}/gu) || []).length;
  return letters >= MIN_CHARS && plain.trim() !== String(command || '').trim();
}

// OpenCode runs the tool while it is still storing the model's reply: the text part before the call can still be empty
// (its words are only saved when the text ends). So wait, briefly, until that part is finished.
async function findWords(client, sessionID, callID) {
  const until = Date.now() + WAIT_MS;
  for (;;) {
    for (const limit of [3, 0]) {   // newest messages first, then the whole session
      const res = await client.session.messages({ path: { id: sessionID }, query: limit ? { limit } : {} });
      for (const m of [...(res.data || [])].reverse()) {
        const w = wordsBefore(m.parts || [], callID);
        if (w !== null) return w;
      }
    }
    if (Date.now() > until) return null;
    await sleep(150);
  }
}

// OpenCode v1 plugin shape (default export with id + server): only this runs, not the helpers above.
export default {
  id: 'northstar-shell-explain',
  server: async ({ client }) => ({
    'tool.execute.before': async (input, output) => {
      if (input.tool !== SHELL) return;
      let words;
      try { words = await findWords(client, input.sessionID, input.callID); }
      catch { throw new Error('Northstar could not check this shell command for its explanation, so it did not run. Try again.'); }
      if (!explained(words, output.args && output.args.command)) throw new Error(REFUSED);
    },
  }),
};
