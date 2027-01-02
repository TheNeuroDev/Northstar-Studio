// What the fake gateways of the page tests answer where the shape matters. contract.js holds each one against the real
// gateway: a key that is missing there, or of another type, fails. So a fake answer can't drift away from the real one.
const range = () => ({ wh: 100, cents: 1.8, jobs_wh: 60, jobs_c: 1.1, idle_wh: 40, idle_c: 0.7, by_kind: {} });
exports.energy = () => ({ rate: { price_c: 18, enabled: true, count: 'work', total_c: 18 }, power: { gpu_measured: true, cpu_counter: true, doing: 'idle' }, today: range(), week: range(), month: range(), all: range(), since: '2026-12-01' });
exports.shortcuts = () => ({ here: true, asked: false, desktop: false, start: false, taken: false });
exports.energyDetails = () => ({ range: 'month', rate_c: 18, total: range(), studio: [], chats: [], other: [] });
exports.codeSettings = () => ({ websearch: false, webfetch: false, webfetch_ask: true, gwadmin: false, bash: 'ask', explain: true, fence: true, admin: false, habits: true, bigjobs: true, loopguard: true, loop_reads: 3, loop_compactions: 3,
  freshsummary: true, aboutpc: true, pastchats: true, studio: true, sandbox: false, wall_open: [], folders: [], github: false, github_token: false, workspace: false, applying: false, skills: [], mcp: [],
  catalog: [{ id: 'context7', title: 'Library docs (Context7)', about: 'Current docs for libraries.', sends: 'Library names go to Context7.', who: 'Context7', added: false }] });
// What only the owner at the computer may switch on (Get-RiskyCodeChange, gw\code.ps1): the gateway answers a phone with 403.
exports.ownerOnly = (b, now) => 'fence' in b && !b.fence && now.fence || 'admin' in b && b.admin && !now.admin || b.bash === 'allow' && now.bash !== 'allow' || 'webfetch_ask' in b && !b.webfetch_ask && now.webfetch_ask
  || Array.isArray(b.folders) && b.folders.some(f => { const had = now.folders.find(x => x.path === f.path); return !had || f.write && !had.write; }) || !!(b.mcp_add && b.mcp_add.command);
exports.OWNER_ONLY = "Turning the fence off is only allowed at the computer that runs Northstar, by the Windows user it runs as (open http://127.0.0.1:1240 there).";
