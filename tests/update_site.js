// A made-up internet for tests\manage_update_test.ps1: http://127.0.0.1:<port>/<host>/<path> is the file <folder>\<host>\<path>, and what
// was asked for stands in <folder>\asked.txt.   node tests\update_site.js 18791 <folder>
const http = require('http'), fs = require('fs'), path = require('path'), [port, dir] = process.argv.slice(2);
http.createServer((q, r) => {
  const p = decodeURIComponent(new URL(q.url, 'http://x').pathname), f = path.join(dir, p); fs.appendFileSync(path.join(dir, 'asked.txt'), q.url + '\n');
  if (p.includes('..') || !fs.existsSync(f) || !fs.statSync(f).isFile()) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { 'content-length': fs.statSync(f).size }); fs.createReadStream(f).pipe(r);
}).listen(+port, '127.0.0.1');
