// Chats: one file per chat in the Chats folder (c_<id>.json, written by the page), the same files the Windows gateway keeps.
'use strict';
const fs = require('fs'), path = require('path');
const { DIRS, json, bad, log, readBody, readObj, isObj, toTrash, writeFile } = require('./base.js');
const ID = /^c_[A-Za-z0-9]{6,40}$/, file = id => path.join(DIRS.chats, id + '.json');
const index = new Map();   // id -> what the list shows
function meta(c) {
  const m = Array.isArray(c.messages) ? c.messages : [], first = m.find(x => x && x.role === 'user');
  return { id: c.id, title: String(c.title ?? ''), created: c.created ?? null, updated: c.updated ?? null, count: m.length, preview: String((first && first.text) ?? '').slice(0, 120) };
}
for (const f of fs.readdirSync(DIRS.chats)) {
  if (!/^c_.*\.json$/.test(f)) continue;
  try { const c = JSON.parse(fs.readFileSync(path.join(DIRS.chats, f), 'utf8')); if (ID.test(c.id)) index.set(c.id, meta(c)); } catch { log(`bad chat file ${f}`); }
}
module.exports = async (req, m, p) => {
  if (m === 'GET' && p === '/gw/chats') return json(200, { chats: [...index.values()].sort((a, b) => (+b.updated || 0) - (+a.updated || 0)) });
  if (m === 'GET') {
    const id = p.slice('/gw/chats/'.length); if (!ID.test(id) || !index.has(id)) return bad(404, 'not found');
    return new Response(fs.readFileSync(file(id)), { headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' } });
  }
  if (m === 'POST' && p === '/gw/chats/save') {
    const b = await readBody(req); let c; try { c = JSON.parse(b.toString('utf8')); } catch {}
    if (!isObj(c) || typeof c.id !== 'string' || !ID.test(c.id)) return bad(400, 'bad chat');
    writeFile(file(c.id), b); index.set(c.id, meta(c)); return json(200, { ok: true });   // kept exactly as the page sent it
  }
  if (m === 'POST' && p === '/gw/chats/delete') {
    for (const id of [].concat((await readObj(req)).ids ?? [])) {
      if (typeof id !== 'string' || !ID.test(id)) continue;
      if (fs.existsSync(file(id))) toTrash(file(id), path.join(DIRS.chats, '.trash', id + '.json'));
      index.delete(id);
    }
    return json(200, { ok: true });
  }
};
module.exports.index = index;
