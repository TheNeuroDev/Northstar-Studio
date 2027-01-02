const fs = require('fs');
for (const [f, a, b] of [['chats-list.js', 'w.getDate() - 6)', 'w.getDate() - 60)'], ['chats.js', 'ask: p.ask, after, text', 'ask: i ? newAsk() : p.ask, after, text'], ['chats-box.js', 'D.edit || D.text || input.value || D.add.length) return;', 'D.edit) return;'],
  ['chats.js', "if (/^https?:\\/\\//i.test(u)) { a.href = u;", 'if (u) { a.href = u;'], ['chats.js', "f[k] = (o[k].at ? f[k].slice(0, o[k].at) : '') + o[k].more;", 'f[k] = f[k] + o[k].more;'], ['chats.js', 'msgs.replaceChildren(); for (const p of S.sending) if (p.chat === S.id) msgs.append(p.node); }', 'msgs.replaceChildren(); S.sending = []; }']].filter(x => x[0] === 'chats-box.js')) {
  const p = 'desktop/web/' + f, s = fs.readFileSync(p, 'utf8'); if (s.split(a).length !== 2) { console.log('NOT PLANTED', f, a); continue; } fs.writeFileSync(p, s.replace(a, () => b)); console.log('planted', f, b.slice(0, 50));
}
