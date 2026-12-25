// Memory shared by Chat and Code: notes kept across chats, in <Chats>/memory.json (same file and rules as gw/memory.ps1).
'use strict';
const fs = require('fs'), path = require('path');
const { DIRS, json, bad, log, readObj, isObj, readJson, writeFile, newId } = require('./base.js');
const FILE = path.join(DIRS.chats, 'memory.json'), MAX_ITEMS = 200, MAX_CHARS = 1000, TOPICS = ['about', 'prefs', 'projects', 'other'];
const topic = t => { t = String(t ?? '').toLowerCase(); return TOPICS.includes(t) ? t : 'other'; };
const tidy = t => String(t ?? '').trim().replace(/\s+/g, ' ');
const note = (id, text, at, from, t) => ({ id, text, at: Math.trunc(Number(at)) || 0, from: String(from ?? '').replace(/[^a-z]/g, ''), topic: topic(t) });
function load() {
  const d = readJson(FILE);
  if (!isObj(d)) { if (fs.existsSync(FILE)) { log('memory: unreadable memory.json, kept as memory.json.bad'); try { fs.copyFileSync(FILE, FILE + '.bad'); } catch {} } return { enabled: true, auto: true, items: [] }; }
  return { enabled: d.enabled === undefined || !!d.enabled, auto: d.auto === undefined || !!d.auto,
    items: (Array.isArray(d.items) ? d.items : []).filter(i => i && i.id && i.text).map(i => note(String(i.id), String(i.text), i.at, i.from, i.topic)) };
}
module.exports = async (req, m, p) => {
  if (m === 'GET' && p === '/gw/memory') return json(200, load());
  if (m !== 'POST') return bad(405, 'method');
  const d = await readObj(req), mem = load(), what = p.slice('/gw/memory/'.length);   // read after the body, so two saves can't cross
  const done = extra => { writeFile(FILE, JSON.stringify(mem)); return json(200, { ...mem, ...extra }); };
  const tooLong = t => t.length > MAX_CHARS && bad(400, `A memory can be at most ${MAX_CHARS} characters.`);
  if (what === 'add') {
    const text = tidy(d.text); if (!text) return bad(400, 'Nothing to remember.');
    if (tooLong(text)) return tooLong(text);
    const same = mem.items.find(i => i.text.toLowerCase() === text.toLowerCase()); if (same) return json(200, { ...mem, item: same });
    if (mem.items.length >= MAX_ITEMS) return bad(400, `Memory is full (${MAX_ITEMS} notes). Delete some first.`);
    const item = note(newId('m'), text, Date.now(), d.from, d.topic);
    if (item.from === 'code' && !(mem.enabled && mem.auto)) return bad(403, 'Saving memories automatically is off.');
    mem.items.push(item); return done({ item });
  }
  if (what === 'edit') {
    const item = mem.items.find(i => i.id === d.id); if (!item) return bad(404, 'That note is gone (deleted somewhere else?).');
    if ('text' in d) { const t = tidy(d.text); if (!t) return bad(400, 'A note needs some text. To remove it, delete it.'); if (tooLong(t)) return tooLong(t); item.text = t; }
    if ('topic' in d) { if (!TOPICS.includes(d.topic)) return bad(400, 'Topic must be about, prefs, projects or other.'); item.topic = d.topic; }
    return done({ item });
  }
  if (what === 'delete') { const ids = new Set([].concat(d.ids ?? [])); mem.items = mem.items.filter(i => !ids.has(i.id)); return done(); }
  if (what === 'restore') {
    for (const i of [].concat(d.items ?? [])) {
      const text = isObj(i) ? tidy(i.text) : '';
      if (!text || text.length > MAX_CHARS || !/^m_[0-9a-f]{12}$/.test(i.id) || mem.items.length >= MAX_ITEMS || mem.items.some(x => x.id === i.id)) continue;
      mem.items.push(note(i.id, text, i.at, i.from, i.topic));
    }
    return done();
  }
  if (what === 'enabled') { mem.enabled = !!d.on; return done(); }
  if (what === 'auto') { mem.auto = !!d.on; return done(); }
  return bad(404, 'not found');
};
