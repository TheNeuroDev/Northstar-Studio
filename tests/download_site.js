// A made-up internet for downloads_switch_test.ps1: http://127.0.0.1:<port>/models.example/<name>.gguf is a file of 24 MB that
// always has the same content (its middle can be asked for).
//   node tests\download_site.js <port> <folder>     <folder>\slow present: 1 MB a second; <folder>\asked.txt: every request
const http = require('http'), fs = require('fs'), path = require('path'), crypto = require('crypto');
const [port, dir] = [+process.argv[2], process.argv[3]], MB = 1 << 20, SIZE = 24 * MB;
const files = {};
const made = name => files[name] ||= (() => { const b = Buffer.alloc(SIZE), s = crypto.createHash('sha256').update(name).digest(); for (let i = 0; i < SIZE; i += 32) s.copy(b, i), b.writeUInt32LE(i, i); b.write('GGUF', 0); return b; })();
if (!port) { process.stdout.write(crypto.createHash('sha256').update(made(dir)).digest('hex')); process.exit(); }   // download_site.js 0 <name>: its checksum
http.createServer(async (q, r) => {
  fs.appendFileSync(path.join(dir, 'asked.txt'), `${q.url} ${q.headers.range || ''}\n`);
  const m = /^\/models\.example\/([\w-]+)\.gguf$/.exec(q.url); if (!m) { r.writeHead(404); r.end(); return; }
  const b = made(m[1]), g = /^bytes=(\d+)-(\d*)$/.exec(q.headers.range || ''), from = g ? +g[1] : 0, to = g && g[2] ? Math.min(+g[2] + 1, SIZE) : SIZE;
  if (from >= SIZE) { r.writeHead(416, { 'content-range': `bytes */${SIZE}` }); r.end(); return; }
  r.writeHead(g ? 206 : 200, Object.assign({ etag: '"v1"', 'content-length': to - from }, g ? { 'content-range': `bytes ${from}-${to - 1}/${SIZE}` } : {}));
  for (let i = from; i < to && !r.destroyed; i += MB / 8) {
    if (!r.write(b.subarray(i, Math.min(i + MB / 8, to)))) await new Promise(d => { const go = () => { r.off('drain', go); r.off('close', go); d(); }; r.on('drain', go); r.on('close', go); });
    if (fs.existsSync(path.join(dir, 'slow'))) await new Promise(d => setTimeout(d, 125));
  }
  r.end();
}).listen(port, '127.0.0.1');
