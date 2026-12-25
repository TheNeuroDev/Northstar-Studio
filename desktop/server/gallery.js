// The archive (Gallery): gallery.jsonl in the Studio folder, one line per item, and its files. Same files as gw/gallery.ps1.
'use strict';
const fs = require('fs'), path = require('path');
const { DIRS, json, bad, log, readObj, isObj, inside, unescape, sendFile, writeFile, toTrash } = require('./base.js');
const OUT = DIRS.studio, TRASH = path.join(OUT, '.trash'), INDEX = path.join(OUT, 'gallery.jsonl'), DELETED = path.join(OUT, 'deleted.jsonl');
const lines = f => { try { return fs.readFileSync(f, 'utf8').split(/\r?\n/).filter(l => l.trim()); } catch { return []; } };
const parse = l => { try { const o = JSON.parse(l); return isObj(o) ? o : null; } catch { return null; } };
const save = (f, list) => writeFile(f, list.map(l => l + '\n').join(''));
const items = lines(INDEX).map(parse).filter(Boolean);   // oldest first, as in the file
const rewrite = () => save(INDEX, items.map(e => JSON.stringify(e)));
const asIds = d => new Set([].concat(d.ids ?? []).filter(Boolean).map(String));

function remove(want) {
  const gone = [], notes = [];
  for (let i = items.length - 1; i >= 0 && want.size; i--) {
    const e = items[i], id = String(e.id); if (!want.delete(id)) continue;
    const moved = [];
    for (const rel of new Set([e.file, e.thumb, e.mesh, ...(isObj(e.files) ? Object.values(e.files) : [])].filter(r => typeof r === 'string' && r))) {   // a 3D item has several files
      const full = inside(OUT, rel); if (!full || !fs.existsSync(full)) continue;
      const trash = rel.replace(/[\\/]/g, '_'); toTrash(full, path.join(TRASH, trash)); moved.push({ rel, trash });
    }
    notes.push(JSON.stringify({ at: Date.now(), pos: i, entry: e, moved })); items.splice(i, 1); gone.push(id);
  }
  // The notes first: if this stops in between, the item can still be brought back.
  if (gone.length) { fs.appendFileSync(DELETED, notes.join('\n') + '\n'); rewrite(); }
  return { removed: gone.length, ids: gone };
}
function restore(want) {
  const all = lines(DELETED), keep = [], put = [], live = new Set(items.map(e => String(e.id)));
  for (const l of all.slice().reverse()) {   // newest note first: after a second delete, its latest copy
    const n = parse(l); if (!n || !isObj(n.entry)) continue;
    const id = String(n.entry.id); if (!want.has(id) || live.has(id)) { keep.unshift(l); continue; }
    const files = (Array.isArray(n.moved) ? n.moved : []).filter(isObj).map(v => ({ src: inside(TRASH, v.trash), dst: inside(OUT, v.rel) }));
    if (!files.every(f => f.dst && ((f.src && fs.existsSync(f.src)) || fs.existsSync(f.dst)))) continue;   // its files are gone for good: so is the note
    for (const f of files) if (f.src && fs.existsSync(f.src) && !fs.existsSync(f.dst)) { fs.mkdirSync(path.dirname(f.dst), { recursive: true }); fs.renameSync(f.src, f.dst); }
    live.add(id); put.push(n.entry);
  }
  for (const e of put.sort((a, b) => (+a.created || 0) - (+b.created || 0))) {   // back where it was, by its date
    const at = items.findIndex(x => (+x.created || 0) > (+e.created || 0)); items.splice(at < 0 ? items.length : at, 0, e);
  }
  if (put.length) rewrite();
  if (keep.length !== all.length) save(DELETED, keep);
  return { restored: put.length, ids: put.map(e => String(e.id)) };
}
// Deleted pictures and chats stay 30 days. At start and once a day.
function prune() {
  const cut = Date.now() - 30 * 864e5; let n = 0;
  for (const d of [TRASH, path.join(DIRS.chats, '.trash')]) for (const f of fs.readdirSync(d)) {
    const p = path.join(d, f); try { const s = fs.lstatSync(p); if (s.isFile() && s.mtimeMs < cut) { fs.unlinkSync(p); n++; } } catch {}
  }
  const all = lines(DELETED), keep = all.filter(l => { const o = parse(l); return o && o.at >= cut; });
  if (keep.length !== all.length) save(DELETED, keep);
  if (n) log(`trash: removed ${n} items older than 30 days`);
}
module.exports = async (req, m, p) => {
  if (m === 'GET' && p === '/gw/gallery') return json(200, { items: items.slice().reverse(), count: items.length });
  if ((m === 'GET' || m === 'HEAD') && p.startsWith('/gw/file/')) {
    const rel = unescape(p.slice(9)), full = rel === null ? null : inside(OUT, rel);
    // Compared in small letters: a Mac's disk finds .TRASH too.
    if (!full || full.toLowerCase().startsWith(TRASH.toLowerCase() + path.sep)) return bad(404, 'not found');
    return sendFile(req, full, 'private, max-age=31536000, immutable');
  }
  if (m === 'POST' && p === '/gw/delete') return json(200, remove(asIds(await readObj(req))));
  if (m === 'POST' && p === '/gw/restore') return json(200, restore(asIds(await readObj(req))));
};
Object.assign(module.exports, { items, prune });
