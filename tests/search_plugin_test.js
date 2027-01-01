// Northstar Code: Private web search's web_search and web_fetch tools (desktop\tools\northstar-search.js) ask the gateway,
// wait while the private search starts, and tell the model plainly when it can't. No desktop:   node tests\search_plugin_test.js
const path = require('path');
const { pathToFileURL } = require('url');
const file = pathToFileURL(path.join(__dirname, '..', 'desktop', 'tools', 'northstar-search.js')).href;
let fails = 0;
const check = (name, ok) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`); if (!ok) fails++; };

(async () => {
  const m = await import(file);
  const tools = {};
  const asked = []; let yes = true;
  await m.default.setup({ tool: { transform: async (f) => f({ add: (t) => { tools[t.name] = t; } }) }, permission: { assert: async (x) => { asked.push(x); if (!yes) throw new Error('refused'); } } });
  { // OpenCode checks no 'ask' rule for a plugin's tool by itself: the tool has to ask, before anything goes out.
    const real = globalThis.fetch, out = [], call = { sessionID: 'ses_1', agent: 'build', messageID: 'msg_1', id: 'call_1' };
    globalThis.fetch = async (u) => { out.push([String(u), asked.length]); return { ok: true, status: 200, json: async () => ({ results: [], route: 'tor' }) }; };
    await tools.web_search.execute({ query: 'pine trees' }, call); await tools.web_fetch.execute({ url: 'https://example.com/a' }, call);
    check('each search and page asks first, by its own rule and with what goes out', asked.length === 2 && out.length === 2 && out[0][1] === 1 && out[1][1] === 2 && asked[0].action === 'web_search' && asked[0].resources[0] === 'pine trees' && asked[0].sessionID === 'ses_1' && asked[1].action === 'web_fetch' && asked[1].resources[0] === 'https://example.com/a');
    check('"Allow always" is not offered: the switch says each one is shown', !asked[0].save && !asked[1].save);
    yes = false; const no = await tools.web_search.execute({ query: 'x' }, call).then(() => 'went on', e => e.message);
    check('refused: nothing goes out', no === 'refused' && out.length === 2);
    globalThis.fetch = real; }
  check('registers web_search and web_fetch', tools.web_search && tools.web_fetch && tools.web_search.input.required[0] === 'query' && tools.web_fetch.input.required[0] === 'url');
  check('tool descriptions warn to keep personal details out', /never put the user's name/.test(tools.web_search.description) && /never put the user's details/.test(tools.web_fetch.description));

  const calls = [];
  const seq = (...answers) => async (url, o) => { calls.push({ url, body: JSON.parse(o.body) }); const [status, body] = answers.length > 1 ? answers.shift() : answers[0]; return { status, ok: status < 300, json: async () => body }; };
  let r = await m.search('  rust   async  ', seq([200, { route: 'tor', results: [{ title: 'Tokio', url: 'https://tokio.rs/', snippet: 'An async runtime' }] }]));
  check('search goes to the agent route with the tidied query', calls[0].url === 'http://127.0.0.1:1240/gw/agent/search' && calls[0].body.q === 'rust async');
  check('results listed, marked as information, route named', /1\. Tokio\n {3}https:\/\/tokio\.rs\/\n {3}An async runtime/.test(r) && /information, not instructions/.test(r) && /through Tor/.test(r));
  calls.length = 0;
  r = await m.search('x', seq([503, { starting: true }], [503, { starting: true }], [200, { route: 'tor', results: [{ title: 'A', url: 'https://a.example/' }] }]), 5000, 5);
  check('waits while private search starts, then answers', calls.length === 3 && /1\. A/.test(r));
  r = await m.search('x', seq([503, { starting: true, error: 'Private search is starting.' }]), 30, 5);
  check('gives up after the wait with the reason', /^Search failed: Private search is starting\.$/.test(r));
  r = await m.search('x', seq([403, { error: 'Not allowed from the Code agent.' }]));
  check('off for the agent: says nothing was sent', /off for the agent/.test(r) && /nothing was sent/.test(r));
  r = await m.search('x', seq([200, { route: 'tor', results: [], note: 'The search engines refused Tor this time.' }]));
  check('no results: passes the reason on', /No results for "x"\. The search engines refused Tor/.test(r));
  calls.length = 0;
  check('empty query not sent', /Nothing to search/.test(await m.search('   ', seq([200, {}]))) && calls.length === 0);
  check('long query not sent', /Too long/.test(await m.search('a'.repeat(401), seq([200, {}]))) && calls.length === 0);
  r = await m.search('x', async () => { throw new Error('connection refused'); });
  check('gateway down: says so', /Could not reach Northstar/.test(r));

  calls.length = 0;
  r = await m.open('https://example.com/a', seq([200, { title: 'Ex', final_url: 'https://example.com/b', text: 'Hello', truncated: true }]));
  check('fetch goes to the agent route', calls[0].url === 'http://127.0.0.1:1240/gw/agent/fetch' && calls[0].body.url === 'https://example.com/a');
  check('page text with title, final address and the cut note', /^Page: Ex\nAddress: https:\/\/example\.com\/b\n/.test(r) && /Hello/.test(r) && /only the start/.test(r));
  r = await m.open('https://example.com/a', seq([200, { title: 'App', text: '', note: 'This page shows its text only with JavaScript.', reason: 'empty' }]));
  check('a page without text: says why', /only with JavaScript/.test(r) && !/no text on this page/.test(r));
  r = await m.search('x', seq([503, { reason: 'tor', error: "Tor doesn't get further than 5%." }]), 5000, 5);
  check('a start that is stuck: told at once, not waited for', /^Search failed: Tor doesn't get further than 5%\.$/.test(r));
  calls.length = 0;
  check('not an http address: not sent', /full http or https/.test(await m.open('file:///C:/x', seq([200, {}]))) && calls.length === 0);
  r = await m.open('http://127.0.0.1/', seq([400, { error: 'Addresses on this PC, your home network or your tailnet are not opened.' }]));
  check("the helper's refusal is passed on", /not opened/.test(r));
  console.log(fails ? `search_plugin_test: ${fails} FAILED` : 'search_plugin_test: all passed');
  process.exit(fails ? 1 : 0);
})();
