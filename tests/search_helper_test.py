"""Tests for tools/search_helper.py (Private web search), with no Tor, no SearXNG and no internet.

  python tests/search_helper_test.py            # fast layer (tests/run.ps1); page fetches are skipped without curl_cffi

Checks: settings fall back to safe defaults (off, Tor); page addresses on this PC, the home network or the tailnet are
refused; HTML becomes plain text without scripts; SearXNG's generated settings bind to 127.0.0.1 and use Tor; the HTTP
side refuses requests without the key, from web pages or for another Host; searches are refused while the setting is
off, capped per minute, and answered from a stand-in SearXNG; nothing is logged.
"""
import io
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from contextlib import redirect_stderr
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desktop', 'tools'))
import search_helper as sh  # noqa: E402

fails = []


def check(ok, what):
    print(('ok   ' if ok else 'FAIL ') + what)
    if not ok:
        fails.append(what)


# ---- settings ----
d = sh.clean_settings(None)
check(d['enabled'] is False and d['route'] == 'tor' and d['preview'] is True, 'defaults: off, Tor, preview on')
d = sh.clean_settings({'enabled': 'yes', 'route': 'vpn', 'engines': ['evil', 'brave'], 'perMinute': 999, 'chatPages': True})
check(d['enabled'] is False and d['route'] == 'tor' and d['engines'] == ['brave'] and d['perMinute'] == 10 and d['chatPages'] == 2,
      'bad values fall back to defaults; unknown engines dropped')
check(sh.clean_settings({'route': 'proxy', 'proxy': ''})['route'] == 'tor', 'proxy route with no address falls back to Tor, not direct')
check(sh.clean_settings({'route': 'proxy', 'proxy': 'socks5h://10.0.0.1:1080'})['proxy'] == 'socks5h://10.0.0.1:1080', 'a SOCKS5 proxy address is kept')
for bad in ('ftp://x:1', 'socks5h://host', 'http://h:1/path', 'javascript:alert(1)', 'socks5h://h:1?x=1'):
    check(not sh.valid_proxy(bad), f'proxy refused: {bad}')
check('wikipedia' not in sh.ENGINES, 'no engine that would send a contact address')

# ---- addresses ----
for u in ('http://127.0.0.1:1240/gw/status', 'http://localhost/', 'http://[::1]/', 'http://10.1.2.3/', 'http://192.168.1.1/',
          'http://100.64.0.0/', 'http://169.254.169.254/latest', 'https://mypc.example.ts.net/', 'http://printer.local/',
          'http://intranet/', 'file:///C:/Windows/win.ini', 'http://user:pw@example.test/', 'http://[::ffff:127.0.0.1]/',
          'gopher://example.com/', 'http://0.0.0.0/', 'http://foo.localhost/', 'http://x.onion/'):
    check(bool(sh.url_problem(u)), f'refused: {u}')
for u in ('https://example.com/a?b=c', 'http://93.184.216.34/', 'https://docs.python.org/3/'):
    check(sh.url_problem(u) == '', f'allowed: {u}')

# ---- page text ----
t, x = sh.page_text('<html><head><title> Hi  there </title><script>steal()</script><style>p{}</style></head>'
                    '<body><nav>Menu</nav><h1>Big</h1><p>One &amp; two</p><script>evil()</script><ul><li>a</li><li>b</li></ul>'
                    '<form><input value=secret><button>Go</button></form></body></html>', 'text/html')
check(t == 'Hi there', 'page title read')
check('steal' not in x and 'evil' not in x and 'p{}' not in x and 'secret' not in x and 'Go' not in x, 'scripts, styles and forms dropped')
check('# Big' in x and 'One & two' in x and '- a' in x, 'headings, text and list items kept')
check(sh.page_text('{"a": 1}', 'application/json') == ('', '{"a": 1}'), 'non-HTML text kept as is')
check(sh.decode('caf\xe9'.encode('latin-1'), 'text/html; charset=latin-1') == 'caf\xe9', 'charset from the header')

# ---- SearXNG settings ----
y = sh.searx_settings(sh.clean_settings({'route': 'tor', 'engines': ['brave', 'bing']}), 'k' * 64)
check('bind_address: "127.0.0.1"' in y and f'port: {sh.SEARX_PORT}' in y, 'SearXNG listens on 127.0.0.1 only')
check('using_tor_proxy: true' in y and y.count(f'@127.0.0.1:{sh.TOR_PORT}') == 4, 'Tor route: four Tor circuits and Tor is checked')
check('limiter: false' in y and 'public_instance: false' in y and '- "brave"' in y and 'duckduckgo' not in y, 'local instance, chosen engines only')
yd = sh.searx_settings(sh.clean_settings({'route': 'direct'}), 'k')
check('proxies' not in yd and 'using_tor_proxy' not in yd, 'direct route: no proxy')
try:
    import yaml
    parsed = yaml.safe_load(y)
    check(parsed['server']['bind_address'] == '127.0.0.1' and parsed['outgoing']['using_tor_proxy'] is True
          and [e['name'] for e in parsed['engines']] == ['brave', 'bing'], 'settings.yml is valid YAML')
except ImportError:
    print('skip settings.yml YAML parse (no yaml module)')
rc = sh.torrc('C:\\data')
check(f'SocksPort 127.0.0.1:{sh.TOR_PORT} IsolateSOCKSAuth' in rc and 'ControlPort' not in rc, 'Tor: SOCKS on 127.0.0.1, own circuits, no control port')

# ---- the HTTP side, with a stand-in SearXNG ----
seen = []


class FakeSearx(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        seen.append(self.path)
        b = json.dumps({'results': [{'title': 'T', 'url': 'https://example.com/', 'content': 'snip  pet', 'engines': ['brave']},
                                    {'title': 'bad', 'url': 'javascript:x'}], 'unresponsive_engines': [['bing', 'timeout']]}).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.end_headers()
        self.wfile.write(b)


fake = ThreadingHTTPServer(('127.0.0.1', 0), FakeSearx)
threading.Thread(target=fake.serve_forever, daemon=True).start()
root = tempfile.mkdtemp()
os.makedirs(os.path.join(root, 'config'))


def setcfg(**kw):
    with open(os.path.join(root, 'config', 'search.json'), 'w', encoding='utf-8') as f:
        json.dump(kw, f)


key = sh.write_key(root)
check(open(os.path.join(root, 'secrets', 'search-helper-key.txt'), encoding='utf-8').read() == key, 'key written to secrets')
app = sh.App(root, key, port=0, searx_port=fake.server_address[1], children=False)
srv_err = io.StringIO()

# Run the real HTTP handler on a free port.
import socket  # noqa: E402
s0 = socket.socket(); s0.bind(('127.0.0.1', 0)); app.port = s0.getsockname()[1]; s0.close()
th = threading.Thread(target=app.serve, daemon=True)
with redirect_stderr(srv_err):
    th.start()
    time.sleep(0.4)


def call(path, body=None, headers=None):
    h = {'X-Northstar-Key': key, 'Content-Type': 'application/json'}
    h.update(headers or {})
    h = {k: v for k, v in h.items() if v is not None}
    req = urllib.request.Request(f'http://127.0.0.1:{app.port}{path}', data=None if body is None else json.dumps(body).encode(), headers=h)
    op = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with op.open(req, timeout=10) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b'{}')


with redirect_stderr(srv_err):
    check(call('/status', headers={'X-Northstar-Key': None})[0] == 403, 'no key: refused')
    check(call('/status', headers={'X-Northstar-Key': 'wrong'})[0] == 403, 'wrong key: refused')
    check(call('/status', headers={'Origin': 'http://evil.example'})[0] == 403, 'from a web page (Origin): refused')
    check(call('/status', headers={'Host': 'evil.example'})[0] == 403, 'another Host (DNS rebinding): refused')
    setcfg(enabled=False)
    c, r = call('/search', {'q': 'hello'})
    check(c == 409 and not seen, 'setting off: nothing searched')
    setcfg(enabled=True, perMinute=2)
    c, r = call('/search', {'q': '   '})
    check(c == 400 and not seen, 'empty query refused')
    c, r = call('/search', {'q': '  my   query '})
    check(c == 200 and len(r['results']) == 1 and r['results'][0]['snippet'] == 'snip pet' and r['unresponsive'] == ['bing'],
          'search answered from SearXNG; non-web links dropped')
    check(seen and 'q=my+query' in seen[-1] and 'format=json' in seen[-1], 'query sent to the local SearXNG, spaces tidied')
    call('/search', {'q': 'two'})
    c, r = call('/search', {'q': 'three'})
    check(c == 429, 'searches capped per minute')
    setcfg(enabled=True, fetch=False)
    check(call('/fetch', {'url': 'https://example.com/'})[0] == 409, 'reading pages off: fetch refused')
    setcfg(enabled=True)
    c, r = call('/fetch', {'url': 'http://127.0.0.1:1240/gw/status'})
    check(c == 400 and 'not opened' in r['error'], 'fetch of the gateway refused')
    check(call('/status')[0] == 200, 'status with the key')
    call('/stop', {})
    th.join(10)
    check(not th.is_alive(), 'stop ends the helper')
check(srv_err.getvalue() == '', 'nothing logged (search words never written out)')

# ---- SearXNG's own log: what it says while starting, and nothing of a search afterwards (a made-up SearXNG) ----
with tempfile.TemporaryDirectory() as d:
    os.makedirs(os.path.join(d, 'searx'))
    with open(os.path.join(d, 'searx', '__init__.py'), 'w') as f:
        f.write('import logging\nlogging.basicConfig()\nlogging.getLogger("searx").error("said while starting")\n')
    with open(os.path.join(d, 'searx', 'webapp.py'), 'w') as f:
        f.write('import logging\ndef run():\n    for n in ("searx.network", "werkzeug", "searx.webapp"):\n'
                '        logging.getLogger(n).warning("HTTP Request failed: GET https://example.test/?q=PLANTED")\n'
                '        try: raise OSError("q=PLANTED")\n        except OSError: logging.getLogger(n).exception("engine PLANTED")\n    print("up")\n')
    r = subprocess.run([sys.executable, '-I', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desktop', 'tools', 'searxng_launch.py'), '--src', d, '--settings', os.path.join(d, 's.yml')],
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
    out = r.stdout.decode('utf-8', 'replace')
    check('said while starting' in out and 'up' in out and 'PLANTED' not in out, 'a refused search leaves no words in SearXNG\'s log')

# ---- a real fetch through curl_cffi against a local page (address check off for the test only) ----
try:
    import curl_cffi  # noqa: F401
    have_curl = True
except ImportError:
    have_curl = False
if have_curl:
    hdrs = {}

    class Page(BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_GET(self):
            hdrs[self.path] = dict(self.headers)
            if self.path == '/r':
                self.send_response(302); self.send_header('Location', '/p'); self.end_headers(); return
            if self.path == '/bin':
                self.send_response(200); self.send_header('Content-Type', 'application/zip'); self.end_headers(); self.wfile.write(b'PK'); return
            self.send_response(200)
            self.send_header('Content-Type', 'text/html; charset=utf-8')
            self.send_header('Set-Cookie', 'track=1')
            self.end_headers()
            self.wfile.write(b'<title>Page</title><p>Hello <b>world</b></p><script>x()</script>' + b'z' * 100)

    ps = ThreadingHTTPServer(('127.0.0.1', 0), Page)
    threading.Thread(target=ps.serve_forever, daemon=True).start()
    base = f'http://127.0.0.1:{ps.server_address[1]}'
    cfg = sh.clean_settings({'enabled': True, 'route': 'direct'})
    r = sh.fetch_page(base + '/r', cfg, 600, guard=False)
    check(r['title'] == 'Page' and r['text'].startswith('Hello world') and r['final_url'].endswith('/p'), 'fetch follows a redirect and returns text')
    h = hdrs.get('/p', {})
    check('Cookie' not in h and 'Referer' not in h and 'Mozilla' in h.get('User-Agent', ''), 'no cookie, no referrer, a common browser ID')
    sh.fetch_page(base + '/p', cfg, 600, guard=False)
    check('Cookie' not in hdrs.get('/p', {}), 'a cookie set by a page is not sent back')
    try:
        sh.fetch_page(base + '/bin', cfg, 600, guard=False); check(False, 'non-page refused')
    except ValueError as e:
        check('not a web page' in str(e), 'non-page refused')
    try:
        sh.fetch_page(base + '/p', cfg, 600); check(False, 'address check on by default')
    except ValueError as e:
        check('not opened' in str(e), 'address check on by default')
else:
    print('skip page fetches (curl_cffi not installed)')

print(f'\n{len(fails)} failed' if fails else '\nall passed')
sys.exit(1 if fails else 0)
