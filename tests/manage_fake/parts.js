// The features of the made-up computer. G.m.parts: a test may change it; works.parts is what goes on (told as "manage"). A removal takes G.m.removeMs
// and ends with G.m.removeFails when that is set. The answer waits for the end, but no longer than G.m.answerMs (parts.rs: 12 seconds), then it says { going: true }.
const GB = 1e9, by = (name, url) => ({ name, url });
exports.start = (G, tell) => {
  const part = (key, name, about, o) => ({ key, name, about, by: by('Test Engine ' + name, 'https://example.test/' + key), in: false, get: GB, keep: null, runs: 'well', why: '', removable: true, stays: '', model: 'none', state: null, ...o });
  Object.assign(G.m, { free: 81 * GB, busy: '', removeMs: 150, answerMs: 12000, removeFails: '' });
  G.m.parts = [
    part('llm', 'Chat', 'Talk with a model that runs on this computer.', { in: true, keep: 1.2 * GB, model: 'has' }),
    part('code', 'Code', 'A helper that writes and changes code in your projects.', { in: true, keep: .4 * GB, removable: false, stays: 'It stays until you uninstall Northstar, because it has a sign-in of its own.', model: 'has' }),
    part('image', 'Image and video', 'Makes and changes pictures and short videos.', { get: 1.6 * GB, model: 'needs', why: 'Your graphics card has 12 GB.' }),
    part('voice', 'Voice', 'Reads text aloud, in a voice you choose.', { get: 2.9 * GB, runs: 'slowly', why: 'Part of it runs on the processor.', model: 'needs' }),
    part('music', 'Music', 'Song generation from a description.', { get: 90 * GB, runs: 'no', why: 'It needs more memory than there is.', model: 'needs' }),
    part('clip', 'Clip', 'Finds the best moments of a long video.', { in: true, keep: 3.1 * GB }),
    part('cad', '3D models', 'Makes 3D models from a description.')];
  const works = () => { const l = G.m.parts.filter(p => p.state).map(p => ({ key: p.key, ...p.state })); if (l.length) G.m.works.parts = l; else delete G.m.works.parts; tell('manage'); };
  // state: null = it is in now, 'out' = left out, or { state, text, done, total, error, again, line }.
  G.m.part = (key, state) => { const p = G.m.parts.find(p => p.key === key); if (state === null) Object.assign(p, { in: true, keep: p.get, state }); else p.state = state === 'out' ? null : { text: '', done: 0, total: 0, error: '', again: true, line: false, ...state }; works(); };
  const wait = ms => new Promise(r => setTimeout(r, ms));
  return { parts: async (b, post) => {
    if (!post) return G.m.partsFail ? [500, { error: 'You cannot call a method on a null-valued expression.' }] : { parts: G.m.parts.filter(p => p.key !== 'cad' || p.in), free: G.m.free, busy: G.m.busy }   /* as the program: 3D parts only where they are already */;
    const p = G.m.parts.find(p => p.key === b.key); if (!p) return [404, { error: 'There is no such feature.' }];
    if (b.do === 'remove') { if (!G.m.here) return [403, { error: 'Features can be removed only on the computer itself.' }]; if (G.m.held === p.key) return [409, { error: `${p.name} is working right now. Wait until it is done, then try again.` }]; 
      if (p.state) return [409, { error: `${p.name} is already being removed.` }]; const was = p.keep; let late = false; G.m.busy = p.key; Object.assign(p, { in: false, keep: null }); G.m.part(p.key, { state: 'running', text: 'removing it', again: false });
      const end = wait(G.m.removeMs).then(() => { G.m.busy = ''; const why = G.m.removeFails; Object.assign(p, !why ? { get: 1.2 * GB } : late ? { still: was } : { in: true, keep: was }); G.m.part(p.key, why && late ? { state: 'failed', error: why, again: false } : 'out'); return why; });
      const why = await Promise.race([end, wait(G.m.answerMs).then(() => null)]); if (why) return [409, { error: why }]; if (why === null) { late = true; return { ok: true, going: true }; }
    } else { if (p.still) Object.assign(p, { in: true, keep: p.still, still: 0 }); G.m.part(p.key, b.do === 'skip' || p.in ? 'out' : { state: 'waiting', text: '' }); }
    return { ok: true };
  } };
};
