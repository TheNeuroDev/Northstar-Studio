// Northstar Code: the `studio_job` tool. Hands an image, speech or music job to Northstar's Studio (gw\agentjob.ps1).
// OpenCode 2 plugin, installed into the system config's plugins folder by mode.ps1 Sync-OcPlugins.
// Most GPUs can't hold the code model and a Studio model at once, so the job doesn't run while the agent waits:
// Northstar waits for the agent's turn to end, unloads the code model, runs the job, copies the result into the
// project's studio/ folder, loads the code model again and sends the agent a message with the files and its note.
// The gateway decides: it takes this request from the agent's Windows user only while Code > Settings allows Studio jobs.
const GATEWAY = 'http://127.0.0.1:1240';   // the gateway's fixed port (gateway.ps1 $Port)
const TOOL = 'studio_job';

export async function queue(input, sessionID, fetchImpl = fetch) {
  input = input || {};
  if (!sessionID) return 'Northstar could not tell which chat this is, so nothing was queued.';
  const body = { session: sessionID, mode: input.mode, prompt: String(input.prompt || ''), note: String(input.note || ''), options: input.options || {} };
  let r;
  try { r = await fetchImpl(GATEWAY + '/gw/agent/job', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }); }
  catch (e) { return 'Could not reach Northstar: ' + e.message; }
  let d = {}; try { d = await r.json(); } catch {}
  if (r.status === 403) return 'Not queued: the user has turned off Studio jobs for the agent (Code > Settings). Tell them how to make it themselves in Studio instead.';
  if (!r.ok) return 'Not queued: ' + (d.error || 'HTTP ' + r.status);
  return 'Queued' + (d.ahead ? ` (${d.ahead} job${d.ahead > 1 ? 's' : ''} ahead)` : '') + '. End your turn now with one short line to the user: ' +
    'Northstar unloads you while the job runs, puts the result in this project\'s studio/ folder, then wakes you with your note. ' +
    'Don\'t wait, poll or call other tools for this job.';
}

export default {
  id: 'northstar-studio',
  async setup(ctx) {
    // The tool's own context may not carry the chat's id, so take it from the call (the same hook the shell plugin uses).
    await ctx.tool.hook('execute.before', async (e) => {
      if (e.tool === TOOL) e.input = Object.assign({}, e.input, { _session: e.sessionID });
    });
    await ctx.tool.transform((editor) => {
      editor.add({
        name: TOOL,
        options: { codemode: false },   // in the model's own tool list; without it OpenCode 2 hides the tool behind a search
        description: 'Make an image, speech (text to speech) or music with Northstar\'s Studio models. The job runs after you end your turn: ' +
          'you are unloaded meanwhile, the result lands in this project\'s studio/ folder, and you get a message with the file names and your note, then carry on. ' +
          'Use it only when the user wants such media made. One call per job; queue several by calling it several times.',
        input: {
          type: 'object',
          properties: {
            mode: { type: 'string', enum: ['image', 'voice', 'music'], description: 'image, voice (speech from text) or music.' },
            prompt: { type: 'string', description: 'image: what to draw. voice: the exact words to speak. music: the style and mood.' },
            note: { type: 'string', description: 'For yourself, read when the job is done: what to do next with the result.' },
            options: {
              type: 'object',
              description: 'Optional. image: shape (square|portrait|landscape|wide|tall), count (1-4), model (a Studio image model key). ' +
                'voice: voice (a saved voice name). music: duration (seconds, 10-300), instrumental (true/false), lyrics (leave out to have them written).',
            },
          },
          required: ['mode', 'prompt', 'note'],
        },
        execute: async (input, c) => ({ content: await queue(input, (c && c.sessionID) || (input && input._session)) }),
      });
    });
  },
};
