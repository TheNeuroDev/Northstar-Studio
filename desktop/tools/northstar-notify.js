// Northstar Code: the `notify` tool. Sends the user a phone ping through Northstar (gw\notify.ps1, ntfy).
// OpenCode 2 plugin, installed into the system config's plugins folder by mode.ps1 Sync-OcPlugins.
// The gateway decides: it takes this one request from the agent's Windows user only while the user has phone
// pings on and "The Code agent sends you a ping" on, and says so otherwise.
const GATEWAY = 'http://127.0.0.1:1240';   // the gateway's fixed port (gateway.ps1 $Port)
const MAX = 500;

export async function send(text, fetchImpl = fetch) {
  text = String(text || '').trim().replace(/\s+/g, ' ');
  if (!text) return 'Nothing to send: give one short sentence.';
  if (text.length > MAX) text = text.slice(0, MAX - 1) + '…';
  let r;
  try { r = await fetchImpl(GATEWAY + '/gw/notify/send', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ text }) }); }
  catch (e) { return 'Could not reach Northstar to send it: ' + e.message; }
  if (r.status === 403) return 'Not sent: the user has turned off pings from the agent. Say it in your reply instead.';
  let d = {}; try { d = await r.json(); } catch {}
  if (!r.ok) return 'Not sent: ' + (d.error || 'HTTP ' + r.status);
  return 'Ping sent to the user\'s phone.';
}

export default {
  id: 'northstar-notify',
  async setup(ctx) {
    await ctx.tool.transform((editor) => {
      editor.add({
        name: 'notify',
        options: { codemode: false },   // in the model's own tool list; without it OpenCode 2 hides the tool behind a search
        description: 'Send the user a short phone ping, for example when long work is done or you are blocked and need them. One plain sentence; they open Northstar to see the rest. Don\'t ping for every small step. Approvals still happen in the page, not in the ping.',
        input: { type: 'object', properties: { text: { type: 'string', description: 'The ping, one plain sentence.' } }, required: ['text'], additionalProperties: false },
        execute: async (input) => ({ content: await send(input && input.text) }),
      });
    });
  },
};
