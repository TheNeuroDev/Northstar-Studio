// Manage: which files are one model, and what each model is for. Only rules, no page: tests\manage_group_test.js. A model is often several
// files (the parts of a split one, the file that lets it see images, a picture model's text encoder and VAE). Map: AGENTS.md "Code map".
const ENDS = 'gguf|safetensors|ckpt|pt|pth|bin|onnx', END = new RegExp(`\\.(${ENDS})$`, 'i');
const QUALITY = [/[-_.](UD[-_])?I?Q\d(_[A-Z0-9]+)*(?=$|[-_.])/gi, /[-_.](bf16|fp16|f16|f32|fp32|fp8)(?=$|[-_.])/gi];
export const leaf = p => p.split('/').pop();
export const bare = p => leaf(p).replace(END, '').replace(/-\d{5}-of-\d{5}$/, '');
// The name without the tags for size, precision and part. Files with the same one belong together.
export const family = p => QUALITY.reduce((n, re) => n.replace(re, ''), bare(p)).replace(/(^|[-_.])mmproj(?=$|[-_.])/gi, '').replace(/[-_.](high|low)([-_.]?noise)?(?=$|[-_.])/gi, '').replace(/^[-_.]+|[-_.]+$/g, '') || p;
const quality = p => { for (const re of QUALITY) { const m = bare(p).match(re); if (m) return m[0].slice(1).replace(/^UD[-_]/i, ''); } return ''; };

export const USES = ['Chat', 'Code', 'Image', 'Edit', 'Video', 'Upscale', 'Voice', 'Music', 'Clip', 'Voice Control'];
export const both = l => l.length > 1 ? l.slice(0, -1).join(', ') + ' and ' + l.at(-1) : l[0] || '';
// "Image: Test (one) (Fast, Edit)": the setting's name, and the choices in the page that lead to it. A name may have brackets of its own.
function setting(u) {
  const t = u.slice(7); let deep = 0, i = t.length - 1; if (t[i] !== ')') return [t, []];
  for (; i >= 0; i--) { if (t[i] === ')') deep++; else if (t[i] === '(' && !--deep) break; }
  return i > 0 ? [t.slice(0, i).trim(), t.slice(i + 1, -1).split(', ')] : [t, []];
}
// What the settings say of a file, as the uses that a person knows.
export function uses(used) {
  const l = new Set();
  for (const u of used || []) {
    if (!u.startsWith('Image')) { l.add(u.replace(/ \(vision\)$/, '')); continue; }
    const roles = u.startsWith('Image: ') ? setting(u)[1].filter(r => r !== 'Backup' && r !== 'Preloaded') : [];
    if (!roles.length) l.add('Image'); for (const r of roles) l.add(r === 'Edit' || r === 'Video' ? r : 'Image');
  }
  const at = u => (USES.indexOf(u) + 1 || 99); return [...l].sort((a, b) => at(a) - at(b));
}

// What a model takes besides text, by the files that are here: one for images, one for sound, or one for both. Video only when the model says it.
const takes = (m, eyes) => { const image = eyes.some(e => e.images !== false); return { image, video: image && m.video === true, sound: eyes.some(e => e.sound === true) }; };
// Censored or not (true, false, or null for not known): of a picture model the files that draw say it. One uncensored file is enough.
// The files that carry a label of your own, or could: none when the program knows it from the files themselves.
const mine = l => { const s = l.filter(f => f.label); return s.some(f => f.label === 'known') ? [] : s; };
const open = l => l.some(f => f.open === true) ? true : l.some(f => f.open === false) ? false : null;

export function models(d) {
  const llm = (d.llm && d.llm.files) || [], mains = llm.filter(f => !f.vision), fam = f => family(f.path).toLowerCase(), out = [];
  // The file for images goes with the model that uses it, whatever it is called, and with all of the same name. In two sizes, a model is two.
  const eyes = new Map(mains.map(m => [m, []]));
  for (const e of llm.filter(f => f.vision)) {
    const by = new Set([fam(e), ...mains.filter(m => (e.used || []).some(u => (m.used || []).includes(u.replace(/ \(vision\)$/, '')))).map(fam)]), l = mains.filter(m => by.has(fam(m)));
    for (const m of l) eyes.get(m).push(e);
    if (!l.length) out.push({ id: 'llm:' + e.path, kind: 'llm', name: family(e.path), files: [e], used: e.used, lone: true, takes: takes(e, [e]) });
  }
  for (const m of mains) { const twin = mains.some(x => x !== m && fam(x) === fam(m)); out.push({ id: 'llm:' + m.path, kind: 'llm', name: [family(m.path), twin && quality(m.path)].filter(Boolean).join(' '), files: [m, ...eyes.get(m)], used: m.used, main: m, sees: eyes.get(m).length > 0, takes: takes(m, eyes.get(m)), open: m.open, label: mine([m]), odd: m.odd || '', length: m.length || null }); }
  // A picture model is a setting with all its files. Files that no setting names go by their name.
  const sets = new Map(), add = (k, name, f, used) => { const g = sets.get(k) || sets.set(k, { kind: 'image', name, files: [], used: [], set: k[0] === '=' }).get(k); g.files.push(f); g.used.push(...used); };
  for (const f of (d.image && d.image.files) || []) {
    const l = (f.used || []).filter(u => u.startsWith('Image: '));
    if (l.length) for (const u of l) { const [name] = setting(u); add('=' + name, name, f, [u]); } else add('~' + fam(f), family(f.path), f, f.used || []);
  }
  // Two settings with the same files are one model. One whose files are all another's too is no model of its own: either it uses that model with
  // less around it, or its own file is gone and only what it shared is left. Then it is out of the list, or a delete would take from the other.
  for (const [k, g] of sets) for (const [k2, big] of g.set ? sets : []) {
    if (k === k2 || !big.set || !sets.has(k2) || !g.files.every(f => big.files.includes(f))) continue;
    if (g.files.includes(big.files.reduce((a, f) => f.bytes > a.bytes ? f : a))) { big.used.push(...g.used); if (g.files.length === big.files.length) big.also = [...(big.also || []), ...(g.also || []), g.name]; }
    sets.delete(k); break;
  }
  for (const [k, g] of sets) { if (g.also) g.name = both([...g.also, g.name]); const one = !g.set && g.files.length === 1; out.push({ ...g, id: 'image:' + (one ? g.files[0].path : k), main: one ? g.files[0] : null }); }
  const has = new Map(); for (const m of out) for (const f of m.files) has.set(f, (has.get(f) || 0) + 1);
  for (const m of out) {
    // What another model needs too stays when this one is deleted.
    const own = m.files.filter(f => has.get(f) === 1); m.goes = own.length ? own : m.files; m.stays = m.files.length - m.goes.length;
    m.uses = uses(m.used); m.bytes = m.files.reduce((a, f) => a + (f.bytes || 0), 0); m.whole = m.files.every(f => f.complete !== false); if (m.kind === 'image') { m.open = open(m.files); m.label = mine(m.files); }
  }
  // Voice, Music and Clip keep models of their own.
  for (const e of d.engines || []) for (const p of e.parts || []) { const n = p.name.split('/'); out.push({ id: `engine:${e.key}:${p.dir}`, kind: 'engine', key: e.key, dir: p.dir, name: n.pop(), by: n.join('/'), bytes: p.bytes, uses: [e.used], now: !!p.in_use, shared: e.key === 'voice-shared', files: [], whole: true }); }
  return out;
}
// The models by use, each once: one that Chat and Code share stands under "Chat and Code". What nothing uses comes last.
export function groups(d) {
  const all = new Map(); for (const m of models(d)) { const k = m.uses.join('+'); if (!all.has(k)) all.set(k, { id: k || 'none', title: both(m.uses) || 'Not used', uses: m.uses, items: [] }); all.get(k).items.push(m); }
  const at = g => g.uses.length ? (USES.indexOf(g.uses[0]) + 1 || 98) + g.uses.length / 10 : 99;
  for (const g of all.values()) g.bytes = [...new Set(g.items.flatMap(m => m.files))].reduce((a, f) => a + (f.bytes || 0), 0) + g.items.reduce((a, m) => a + (m.kind === 'engine' ? m.bytes : 0), 0);
  return [...all.values()].sort((a, b) => at(a) - at(b));
}
// The answer to a delete that a setting stands against, in words for the button.
export function held(used) { const l = uses((used || []).flatMap(u => u.used || [])); return `${both(l) || 'Something'} ${l.length > 1 ? 'use' : 'uses'} it. Press again`; }

// What somebody pasted: { file } for a file, { repo } for a model's page on Hugging Face, { page } for another address, or null.
export function pasted(t) {
  t = t.trim(); if (/^[\w.-]+\/[\w.-]+$/.test(t) && !/^https?:/i.test(t) && !END.test(t)) return { repo: t };
  let u; try { u = new URL(t); } catch { return null; } if (u.protocol !== 'https:') return null;
  const [a, b] = u.pathname.split('/').filter(Boolean);
  return END.test(u.pathname) ? { file: u.href } : u.hostname === 'huggingface.co' && b ? { repo: `${a}/${b}` } : { page: u.href };
}
