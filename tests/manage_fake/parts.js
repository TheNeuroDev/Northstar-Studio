// The features of the made-up computer. G.m.parts: the list, for a test to change; G.m.partsNo: the sentence that every change is refused with.
const F = [['llm', 'Chat', 'Answers you with a model that runs on your computer.', 'llama.cpp', 'ggml-org/llama.cpp', 795e6, 1.5e9], ['code', 'Code', 'Lets your model write and run code in your projects.', 'OpenCode', 'anomalyco/opencode', 172e6, 3e8], ['image', 'Image and video', 'Makes, changes and enlarges pictures, and makes short videos.', 'stable-diffusion.cpp', 'leejet/stable-diffusion.cpp', 983e6, 1.3e9],
  ['voice', 'Voice', 'Reads text aloud in a voice you give it, and talks with you in Chat.', 'Chatterbox', 'resemble-ai/chatterbox', 3708e6, 6.7e9], ['music', 'Music', 'Makes songs from a description.', 'ACE-Step 1.5', 'ace-step/ACE-Step-1.5', 419e7, 7e9], ['clip', 'Clip', 'Cuts short clips with captions out of a long video.', 'AutoClip', 'artbyjazi/autoclip', 3395e6, 4.8e9], ['cad', '3D models', 'Designs parts that you can print.', 'CadQuery', 'CadQuery/cadquery', 35e7, 1.2e9]];
const GET = Object.fromEntries(F.map(f => [f[0], [f[5], f[6]]]));
exports.start = (G, tell) => {
  const HAS = { llm: 'has', image: 'has', voice: 'needs' };
  G.m.parts = F.map(([key, name, about, by, repo, get, keep]) => {
    const is = !['music', 'clip'].includes(key), stays = key === 'code' ? 'Code made a Windows account for its agent, so it goes only when you uninstall Northstar.' : '';
    return { key, name, about, by: { name: by, url: 'https://github.com/' + repo }, in: is, get: is ? null : get, keep, runs: key === 'music' ? 'slowly' : 'well', why: key === 'music' ? 'Your graphics card is small for it, so it takes longer.' : 'Your graphics card has room for it.', removable: is && !stays, stays, model: HAS[key] || 'none', state: null, line: false };
  });
  const of = k => G.m.parts.find(p => p.key === k);
  // What the page hears: G.m.toldParts() after a test changed a state.
  G.m.toldParts = () => { const l = G.m.parts.filter(p => p.state).map(p => ({ key: p.key, ...p.state })); G.m.works.parts = l.length ? l : null; tell(); };
  const state = (state, more = {}) => ({ state, text: '', done: 0, total: 0, error: '', again: false, line: false, ...more });
  return { parts(b, post) {
    if (!post) return { parts: G.m.parts.map(p => G.m.here ? p : { ...p, removable: false, stays: p.in && !p.stays ? 'A feature can only be removed at the computer that runs Northstar.' : p.stays }), free: 212e9, busy: (G.m.parts.find(p => p.state?.state === 'running') || {}).key || '' };
    const p = of(b.key); if (!p) return [400, { error: 'Northstar has no such feature.' }]; if (G.m.partsNo) return [409, { error: G.m.partsNo }];
    if (b.do === 'remove') { if (!G.m.here) return [403, { error: 'A feature can only be removed at the computer that runs Northstar.' }]; if (p.stays) return [409, { error: p.stays }]; [p.get, p.keep] = GET[p.key]; Object.assign(p, { in: false, removable: false, state: null }); }
    else if (b.do === 'add') p.state = state(G.m.parts.some(x => x.state?.state === 'running') ? 'waiting' : 'running', { text: 'downloading it', done: 1e6, total: p.get || 1e9 });
    else if (b.do === 'skip') p.state = null; else return [400, { error: 'use: add, skip or remove' }];
    G.m.toldParts(); return { ok: true };
  } };
};
