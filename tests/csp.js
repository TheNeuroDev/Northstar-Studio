// The rule that the front door sends with its page (RULE in engine-room\src\page.rs), for the page tests: read from there, so the made-up
// Northstar is as strict as the real one. What it refuses stands in the browser's console, and csp.watch makes an error of the test of it.
//   csp.rule(html, host)     csp.watch(page, errors)
const fs = require('fs'), path = require('path'), crypto = require('crypto');
const RULE = /const RULE: &str = "([^"]+)"/.exec(fs.readFileSync(path.join(__dirname, '..', 'engine-room', 'src', 'page.rs'), 'utf8'))[1];
exports.rule = (html, host) => {
  const name = host.split(':')[0], scripts = [...html.replace(/\r\n/g, '\n').matchAll(/<script(?![^>]* src=)[^>]*>([^]*?)<\/script>/g)].map(m => `'sha256-${crypto.createHash('sha256').update(m[1]).digest('base64')}'`);
  // 'unsafe-eval' is for the tests alone: Playwright's waitForFunction needs it. Nothing in the page does.
  return RULE.replace('{scripts}', scripts.join(' ') + " 'unsafe-eval'").replaceAll('{code}', /^(localhost|127\.0\.0\.1)$/.test(name) ? `http://${name}:4097` : `https://${name}:8443`);
};
exports.watch = (page, errors) => page.on('console', m => { if (/Content Security Policy/i.test(m.text())) errors.push('refused by the page\'s own rule: ' + m.text().slice(0, 300)); });
