// A made-up Northstar for model_picks_test.js (no browser) and model_picks_e2e.js (pictures of the page): picks for Chat, Image, Edit
// and Video, and a list of downloads in every state. old: today's gateway, with none of the new fields and no live stream.
'use strict';
const GB = 1073741824, day = d => new Date(Date.now() - d * 864e5).toISOString().slice(0, 10);
const chat = (name, b, o) => Object.assign({ name, params: b + 'B', params_b: b, moe: /A\d+B/.test(name), category: 'General', fit: 'good', run: 'gpu', score: 70, mem: b * .7, quant: 'Q4_K_M', ctx: 131072, date: day(60), license: 'apache-2.0', caps: [], repos: ['maker/' + name.split('/')[1] + '-GGUF'] }, o);
const lengths = (...l) => l.map(([name, ctx, pages, runs, best]) => Object.assign({ name, ctx, pages, runs }, best ? { best } : {}));
const pick = (id, label, quant, bytes, need, o) => Object.assign({ id, family: 'f', label, quant, bytes, need_gb: need, fit: 'fits', disk_ok: true, official: true, nc: false, gated: false, new: false, license: 'apache-2.0', downloads: 1000, updated: '2026-12-01', uploader: 'maker', link: 'https://huggingface.co/maker/' + id, parts: [], steps: [4, 20, 8] }, o);
const D = (id, name, state, o) => Object.assign({ id, name, feature: '', use: [], state, bytes: null, have: 0, speed: null, left: null, files: 1, file: 1, trying: null, why: '', code: '', can: [], asked: 1, changed: 1 }, o);
const DOWNLOADS = () => [
  D('d_getting', 'Example Picture Turbo Q8', 'getting', { feature: 'image', bytes: 12.4 * GB, have: 4.6 * GB, speed: 31 * 1048576, left: 265, files: 3, file: 2, can: ['pause', 'stop'] }),
  D('d_trying', 'Example Chat 27B with a rather long name that has to wrap on a phone', 'getting', { feature: 'chat', use: ['chat', 'code'], bytes: 16.8 * GB, have: 9.1 * GB, trying: { why: 'The connection dropped.', again: 1 }, can: ['pause', 'stop'] }),
  D('d_looking', 'Example Video 5B', 'looking', { can: ['pause', 'stop'] }),
  D('d_checking', 'Example Edit Q4', 'checking', { bytes: 9 * GB, have: 9 * GB, can: ['stop'] }),
  D('d_finishing', 'Example Voice', 'finishing', { bytes: GB, have: GB }),
  D('d_waiting', 'Example Song Maker', 'waiting', { bytes: 7.7 * GB, can: ['pause', 'stop'] }),
  D('d_paused', 'Example Chat 9B', 'paused', { bytes: 5.6 * GB, have: 2.1 * GB, can: ['go-on', 'stop'] }),
  D('d_failed', 'Example Chat 70B', 'failed', { bytes: 41 * GB, have: 20 * GB, why: 'There is not enough free space: it needs 21 GB more and 12 GB are free.', code: 'space', can: ['go-on', 'stop'] }),
  D('d_done', 'Example Chat 4B', 'done', { use: ['chat'], bytes: 3 * GB, have: 3 * GB, can: ['clear'] }),
  D('d_stopped', 'Example Upscaler', 'stopped', { can: ['clear'] })];

function make(o = {}) {
  const S = { old: !!o.old, open: false, downloads: [], sent: [], asked: [], fail: null, n: 0, free: 214 * GB, tell: () => {}, installed: true, weekly: false };
  S.models = [
    chat('maker/Example-27B', 27, { quality: 90, runs: 'slowly', why: 'It needs 17.2 GB and 11.1 GB are free on the graphics card, so part of it runs from regular memory.', open: false, run: 'cpu_offload', contexts: lengths(['Short', 16384, 25, 'slowly', 1], ['Medium', 32768, 50, 'no']) }),
    chat('maker/Example-9B', 9, { quality: 84, runs: 'well', why: 'It needs 6.9 GB and 11.1 GB are free on the graphics card.', open: false, caps: ['vision'], fit: 'perfect', contexts: lengths(['Short', 16384, 25, 'well'], ['Medium', 32768, 50, 'well', 1], ['Long', 131072, 200, 'slowly']) }),
    chat('maker/Example-4B', 4, { quality: 70, runs: 'well', why: 'It needs 3.4 GB and 11.1 GB are free on the graphics card.', open: null, fit: 'perfect', contexts: lengths(['Long', 131072, 200, 'well', 1]) }),
    chat('maker/Example-70B', 70, { quality: 95, runs: 'no', why: 'It needs 41 GB, more than the graphics card and the memory have together.', open: false, fit: 'marginal', run: 'cpu_offload' }),
    chat('fan/Example-9B-Uncensored', 9, { quality: 80, runs: 'well', why: 'It needs 6.9 GB and 11.1 GB are free on the graphics card.', open: true, fit: 'perfect' })];
  S.picks = {
    image: [pick('turbo', 'Example Turbo', 'Q8', 8.7 * GB, 10.2, { runs: 'well', why: 'Its largest part needs 7.9 GB and 11.1 GB are free on the graphics card.', open: false, about: 'Quick, photo-like pictures.', new: true }),
      pick('small', 'Example Turbo', 'Q4_K_M', 5.1 * GB, 6.1, { runs: 'well', why: 'Its largest part needs 4.8 GB and 11.1 GB are free on the graphics card.', open: null, about: 'Quick, photo-like pictures.' }),
      pick('large', 'Example Large', 'F16', 24 * GB, 27, { runs: 'no', why: 'Its largest part needs 23 GB and the graphics card has 12 GB.', fit: 'big', open: false, nc: true, license: 'example-non-commercial' }),
      pick('free', 'Example Free', 'Q8', 6.9 * GB, 8, { runs: 'slowly', why: 'Its largest part needs 11.4 GB and 11.1 GB are free on the graphics card.', open: true, official: false, fit: 'tight' })],
    edit: [pick('edit', 'Example Edit', 'Q4', 9 * GB, 14, { runs: 'no', why: 'Its largest part needs 9.2 GB and the graphics card has 6 GB.', fit: 'big', open: false })],
    video: [], upscale: [pick('up', 'Example_x4', '', 67e6, 1.1, { runs: 'well', why: 'It needs 1.1 GB.', open: null })] };
  const strip = l => S.old ? l.map(({ runs, why, open, contexts, ...x }) => { if (x.repos) delete x.bytes; return x; }) : l;
  const oldTask = d => S.old ? d : Object.assign({ status: d.state, stage: d.state, progress: d.bytes ? Math.round(100 * d.have / d.bytes) : 0 }, d);
  S.live = () => ({ list: S.downloads, free: S.free });
  const acts = { pause: ['paused', ['go-on', 'stop']], 'go-on': ['waiting', ['pause', 'stop']], stop: ['stopped', ['clear']] };
  const add = (name, extra) => { const id = S.old ? 't' + ++S.n : 'd_new' + ++S.n; S.downloads.unshift(S.old ? { id, kind: 'llm', name, status: 'running', stage: 'downloading 1 GB of 4 GB', progress: 25 } : D(id, name, 'looking', { can: ['pause', 'stop'], ...extra })); if (!S.old) S.tell('downloads', S.live()); return id; };
  // [status, answer] of one ask, or null for an address that isn't there.
  S.answer = (m, p, q, b) => {
    (m === 'POST' ? S.sent : S.asked).push({ p, b, q });
    if (S.fail && S.fail.test(p)) return [500, { error: 'test failure' }];
    if (p.startsWith('/api/v1/') && S.old) return [404, null];
    if (p === '/api/v1/models/open') { S.open = b.open; return [200, { ok: true }]; }
    if (p === '/api/v1/downloads/clear') { S.downloads = S.downloads.filter(d => !['done', 'stopped'].includes(d.state)); S.tell('downloads', S.live()); return [200, { ok: true }]; }
    const act = /^\/api\/v1\/downloads\/(\w+)\/([\w-]+)$/.exec(p), d = act && S.downloads.find(x => x.id === act[1]);
    if (act) {
      if (!d) return [404, { error: 'That download is not in the list any more.' }];
      if (act[2] === 'clear') S.downloads = S.downloads.filter(x => x !== d); else { const [state, can] = acts[act[2]]; S.downloads = S.downloads.map(x => x === d ? { ...d, state, can, speed: null, left: null, trying: null } : x); }
      S.tell('downloads', S.live()); return [200, { ok: true }];
    }
    if (S.offline && /^\/gw\/(picker|models\/(fit|hf|download))/.test(p)) return [409, { error: 'Model search and links are unavailable in Offline first.', code: 'offline' }];
    if (p === '/gw/models/fit') return [200, Object.assign({ installed: S.installed, listed: '2026-12-28', weekly: S.weekly, system: { gpu: 'Example GPU', vram_gb: 12, ram_gb: 32 }, models: strip(S.models) }, S.old ? {} : { open_first: S.open })];
    if (p === '/gw/models/hf') { S.repo = q.get('repo'); const n = S.repo.split('/')[1].replace('-GGUF', ''); return [200, { repo: q.get('repo'), files: [...(S.parts ? [1, 2, 3].map(i => ({ path: `${n}-Q4_K_M-0000${i}-of-00003.gguf`, bytes: GB })) : [{ path: n + '-Q4_K_M.gguf', bytes: 3 * GB }]), { path: n + '-Q8_0.gguf', bytes: 5 * GB }, { path: 'mmproj-F16.gguf', bytes: GB / 2 }] }]; }
    if (p === '/gw/models/download') { const id = add(b.name.replace('.gguf', ''), { use: b.use || [] }); return [202, S.old ? { task: id } : { task: id, id }]; }
    if (p === '/gw/picker/install') { const x = Object.values(S.picks).flat().find(x => x.id === b.id), id = add(`${x.label} ${x.quant}`, { bytes: x.bytes }); return [202, Object.assign({ group: 'g', tasks: [id], label: x.label }, S.old ? {} : { id })]; }
    if (p === '/gw/picker') return [200, Object.assign({ source: 'huggingface', vram_gb: 12, free: S.free, skipped: [], families: [{ id: 'f', label: 'Example', ok: true }], picks: strip(S.picks[q.get('feature')] || []) }, S.old ? {} : { open_first: S.open })];
    if (p === '/gw/models/cancel') { S.downloads = S.downloads.filter(d => d.id !== b.task); return [200, { ok: true }]; }
    if (p === '/gw/models') return [200, { llm: { dir: '', files: [{ path: 'Example-4B-Q4_K_M.gguf', bytes: 3 * GB, parts: 1, vision: false, complete: true, used: ['Chat'], ...(S.old ? {} : { runs: 'well', why: 'Fits entirely in VRAM.' }) }] }, image: { dir: '', folders: ['vae'], files: [] }, free: S.free, storage: [], engines: [], hf_token: true, downloads: S.downloads.map(oldTask) }];
    if (p === '/gw/setup') return [200, { first: false, gpu: 'Example GPU', vram_gb: 12, ram_gb: 32, free: S.free, ctx: 32768, cpu_moe: -1, appName: 'Northstar', accent: '', density: '', startView: 'studio', checks: [] }];
    if (p === '/gw/status') return [200, { engine: 'off', ready: false, llm: false, code: false, chat_model: 'Example', code_model: 'Example', busy: 0, tasks: 0, saved: 0, running: [], installed: {} }];
    if (p === '/gw/gallery') return [200, { items: [], count: 0 }];
    if (p === '/gw/chats') return [200, { chats: [] }];
    if (p === '/gw/memory') return [200, { enabled: true, items: [] }];
    if (p === '/gw/code/projects') return [200, { projects: [] }];
    if (p.startsWith('/gw/')) return [200, {}];
    return null;
  };
  return S;
}
module.exports = { make, DOWNLOADS, GB, D, chat, pick };
