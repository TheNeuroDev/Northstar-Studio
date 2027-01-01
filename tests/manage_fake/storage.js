// The disks of the made-up computer. G.m.storage: the answer, for a test to change. G.m.countMs: how long counting takes.
const GB = 1e9, K = [['studio', 'Pictures, videos and music', 64, 1280, 'gallery', 'D:'], ['chats', 'Chats and memory', .4, 212, 'chat', 'C:'], ['code', 'Code projects', 3.1, 9120, 'code', 'C:'], ['models', 'Chat and Code models', 58, 6, 'models', 'C:'], ['image-models', 'Image and video models', 41, 11, 'models', 'C:'], ['sound-models', 'Voice, Music and Clip models', 12, 48, 'models', 'C:'],
  ['features', 'Features', 21, 88210, '', 'C:'], ['deleted', 'Recently deleted', 2.2, 31, '', 'D:'], ['copies', 'Copies and backups', .9, 7, '', 'C:'], ['logs', 'Logs', .012, 14, '', 'C:'], ['northstar', 'Northstar itself', .08, 640, '', 'C:']];
exports.start = (G, tell) => {
  G.m.countMs = 300;
  G.m.storage = { disks: [{ name: 'C:', total: 1000 * GB, free: 212 * GB, ours: 136.5 * GB }, { name: 'D:', total: 2000 * GB, free: 1400 * GB, ours: 66.2 * GB }], kinds: K.map(([key, name, gb, files, open, disk]) => ({ key, name, bytes: gb * GB, files, path: disk + '\\Northstar\\' + key, disk, open })), counted: Date.now() - 180000, counting: false };
  // Before the first count there are no numbers.
  const told = () => G.m.storage.counted ? G.m.storage : { ...G.m.storage, disks: G.m.storage.disks.map(d => ({ ...d, ours: 0 })), kinds: G.m.storage.kinds.map(k => ({ ...k, bytes: 0, files: 0 })) };
  const say = () => { G.m.works.storage = told(); tell(); };
  const count = () => { const s = G.m.storage; s.counting = true; say(); setTimeout(() => { s.counting = false; s.counted = Date.now(); say(); }, G.m.countMs); };
  return { storage(b, post) {
    if (post && b.do === 'empty') { const k = G.m.storage.kinds.find(k => k.key === 'deleted'); k.bytes = k.files = 0; count(); }
    else if (post && b.do === 'count') count(); else if (post) return [400, { error: 'use: count or empty' }];
    else if (!G.m.storage.counted && !G.m.storage.counting) count();
    return told();
  } };
};
