"""Tests for tools/search_helper.py (Private web search), with no Tor, no SearXNG and no internet.

  python tests/search_helper_test.py            # fast layer (tests/run.ps1)

Checks: settings fall back to safe defaults (off, Tor); page addresses on this PC, the home network or the tailnet are
refused, however they are written and at each redirect; HTML becomes plain text without scripts, also from sites that
wrap or break their page; SearXNG's generated settings bind to 127.0.0.1 and use Tor; the HTTP side refuses requests
without the key, from web pages or for another Host; searches are refused while the setting is off, capped per minute,
and answered from a stand-in SearXNG; why a search failed; a slow start is told and waited for (stand-ins for Tor and for
SearXNG's own files, started by the real searxng_launch.py); nothing is logged. Pages come from made-up sites through a
made-up SOCKS5 proxy, with curl_cffi where it is installed and else with a small stand-in for it (class Curl).
"""
import gzip
import http.client
import io
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import types
import urllib.error
import urllib.parse
import urllib.request
from contextlib import redirect_stderr, redirect_stdout
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desktop', 'tools'))
import search_helper as sh  # noqa: E402

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))   # search_measure.py, also when Python runs isolated

fails = []


def check(ok, what):
    print(('ok   ' if ok else 'FAIL ') + what)
    if not ok:
        fails.append(what)


def group(f):
    """Runs one group of checks; one that breaks counts as failed and the others go on."""
    try:
        f()
    except Exception as e:
        check(False, f'{f.__name__}: {type(e).__name__}: {e}')


def fails_with(reason, f, *a, **k):
    """The sentence f failed with, when its reason is this one; else ''."""
    try:
        f(*a, **k)
    except ValueError as e:
        return str(e) if getattr(e, 'reason', None) == reason else ''
    return ''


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



def odd_addresses():
    for u in ('http://127.1/', 'http://0x7f.1/', 'http://0x7f000001/', 'http://2130706433/', 'http://0177.0.0.1/', 'http://017700000001/',
              'http://192.168.257/', 'http://127.0.0.1./', 'http://example.com.0x7f/', 'http://\uff11\uff12\uff17.0.0.1/',
              'http://127\u30020\u30020\u30021/', 'http://%31%32%37.0.0.1/', 'http://127.0.0.1\\.example.com/', 'http://example.com\\@127.0.0.1/',
              'http://127.0.0.1.nip.io/', 'http://192-168-1-1.sslip.io/', 'http://localtest.me/', 'http://LOCALHOST/', 'http://nas.lan./',
              'http://nas.home.arpa/', 'http://nas.internal/', 'http://100.127.0.0/', 'http://172.16.0.1/', 'http://224.0.0.1/',
              'http://[::]/', 'http://[fe80::1]/', 'http://[fe80::1%25eth0]/', 'http://[fc00::1]/', 'http://[fd7a:115c:a1e0::1]/',
              'http://[::ffff:7f00:1]/', 'http://[::ffff:192.168.1.1]/', 'http://[::127.0.0.1]/', 'http://[64:ff9b::7f00:1]/',
              'http://[2002:7f00:1::]/', 'http://[2001:0:1::1]/', 'http://[ff02::1]/', 'http:///a', 'http://a..b.com/'):
        check(bool(sh.url_problem(u)), f'refused: {ascii(u)}')
    for u in ('http://example.com:8080/', 'https://example.com:1240/', 'http://example.com:22/'):
        check(bool(sh.url_problem(u)), f'refused, not a usual web port: {u}')
    for u in ('http://example.com:80/', 'https://example.com:443/x', 'https://[2606:4700::1111]/', 'http://[64:ff9b::808:808]/',
              'https://b\u00fccher.example/', 'https://1and1.com/', 'https://10.example.com/', 'https://a_b.example.com/'):
        check(sh.url_problem(u) == '', f'allowed: {ascii(u)}')
    check(sh.open_address('HTTPS://EXAMPLE.com./a b?q=\u00e9#part')[0] == 'https://example.com/a%20b?q=\u00e9', 'what is opened is what was checked: one plain way to write it')


def looked_up():
    """The direct route looks a name up once, checks each address, and opens that one: a second answer can't lead elsewhere."""
    real, asked = socket.getaddrinfo, []
    answers = {'good.example': ['93.184.216.34', '2606:4700::1111'], 'bad.example': ['93.184.216.34', '192.168.1.1'], 'six.example': ['::ffff:10.0.0.1']}

    def fake(host, *a, **k):
        asked.append(host)
        if host not in answers:
            raise socket.gaierror('not found')
        return [(0, 0, 0, '', (ip, 0)) for ip in answers[host]]
    socket.getaddrinfo = fake
    try:
        check(sh.open_address('https://good.example/', resolve=True)[1] == ['good.example:443:93.184.216.34,[2606:4700::1111]'], 'direct: the address that was checked is the one that is opened')
        check(sh.url_problem('http://bad.example/', resolve=True) != '' and sh.url_problem('http://six.example/', resolve=True) != '', 'direct: one address at home is enough to refuse the name')
        check(bool(fails_with('site', sh.open_address, 'http://nowhere.example/', True)), 'direct: a name that is not found')
        asked.clear()
        check(sh.url_problem('http://bad.example/') == '' and not asked, 'Tor and proxy: the name is not looked up here')
        check(sh.proxy_at_home('socks5h://bad.example:1080') and sh.proxy_at_home('socks5h://nowhere.example:1080') and not sh.proxy_at_home('socks5h://good.example:1080'), 'whether a proxy named by name stands at home')
    finally:
        socket.getaddrinfo = real
    check(sh.proxy_at_home('socks5h://127.0.0.1:1080') and sh.proxy_at_home('http://192.168.1.5:3128') and not sh.proxy_at_home('socks5h://93.184.216.34:1080'), 'whether a proxy stands at home')


group(odd_addresses)
group(looked_up)

# ---- page text ----
t, x = sh.page_text('<html><head><title> Hi  there </title><script>steal()</script><style>p{}</style></head>'
                    '<body><nav>Menu</nav><h1>Big</h1><p>One &amp; two</p><script>evil()</script><ul><li>a</li><li>b</li></ul>'
                    '<form><input value=secret><button>Go</button></form></body></html>', 'text/html')
check(t == 'Hi there', 'page title read')
check('steal' not in x and 'evil' not in x and 'p{}' not in x and 'secret' not in x, 'scripts, styles and what is typed in a form dropped')
check('# Big' in x and 'One & two' in x and '- a' in x, 'headings, text and list items kept')
check(sh.page_text('{"a": 1}', 'application/json') == ('', '{"a": 1}'), 'non-HTML text kept as is')
check(sh.decode('caf\xe9'.encode('latin-1'), 'text/html; charset=latin-1') == 'caf\xe9', 'charset from the header')



def real_pages():
    """Pages that came out empty (finding 81), and others that sites really send."""
    def text(b, ctype='text/html'):
        return sh.page_text(b, ctype)
    check(text('<html><head><title>T</title></head><body><form id="aspnetForm"><div>The council meets on Monday.</div></form></body></html>') == ('T', 'The council meets on Monday.'), 'the whole page in one form (ASP.NET)')
    check(text('<title>T</title><meta charset=utf-8><p>No closed head.') == ('T', 'No closed head.') and text('<html><head><title>T</title><body><p>No closed head.') == ('T', 'No closed head.'), 'no </head>')
    check(text('<body><button>Menu<p>After a button that was never closed.</p>')[1].endswith('After a button that was never closed.'), 'a button that was never closed')
    check('What does it cost?' in text('<h2><button>What does it cost?</button></h2><p>Nothing.</p>')[1], 'a question that is a button')
    check(text('<title>Shop</title><svg><title>Menu icon</title><path/></svg><p>Hello</p>') == ('Shop', 'Hello'), 'an icon\'s title is not the page\'s')
    check(text('<select><option>AF<option>AL<div>After an open list</div>')[1] == 'After an open list' and text('<svg><path><p>After an open icon</p>')[1] == 'After an open icon', 'an unclosed list or icon ends at the next block')
    check(text('<noscript><p>Read it without scripts.</p></noscript><script>app()</script>')[1] == 'Read it without scripts.', 'only <noscript> has text: that is read')
    check('pixel' not in text('<noscript>pixel</noscript><p>Hi</p>')[1], 'else <noscript> stays out')
    check(text('<my-card><template shadowrootmode="open"><p>Inside a component</p></template></my-card>')[1] == 'Inside a component', 'text inside a web component')
    check(text('<p>a</p><![unknown thing]><p>b</p><![if !IE]><p>c</p><![endif]>')[1].split() == ['a', 'b', 'c'], 'Office marks do not end the page')
    check(text('<table><tr><td>Mon</td><td>9-5</td></tr></table>')[1] == 'Mon 9-5', 'table cells stay apart')
    check(text('<rss><channel><title>News</title><item><title><![CDATA[One & two]]></title><description>Text</description></item></channel></rss>', 'application/rss+xml') == ('News', 'One & twoText'), 'a feed')
    cp = '<p>caf\xe9 \u20ac</p>'
    for b, ctype, want, what in (
            (cp.encode('cp1252'), 'text/html; charset=ISO-8859-1', cp, 'ISO-8859-1 is read as browsers do (with the euro sign)'),
            (cp.encode('cp1252'), 'text/html', cp, 'no encoding named and not UTF-8'),
            (cp.encode('utf-8'), 'text/html', cp, 'no encoding named: UTF-8'),
            (cp.encode('utf-8')[:-6], 'text/html', '<p>caf\xe9 \ufffd', 'cut in the middle of a character'),
            (cp.encode('utf-8'), 'text/html; charset="utf-8"', cp, 'the encoding in quotes'),
            (b'\xff\xfe' + cp.encode('utf-16-le'), 'text/html', cp, 'UTF-16 with its mark'),
            ('<meta charset="shift_jis"><p>\u65e5\u672c'.encode('cp932'), 'text/html', '<meta charset="shift_jis"><p>\u65e5\u672c', 'Japanese, named in the page'),
            ('<meta http-equiv="Content-Type" content="text/html; charset=windows-1251"><p>\u0414\u0430'.encode('cp1251'), 'text/html', None, 'Russian, named the old way'),
            (b'<p>x', 'text/html; charset=no-such-thing', '<p>x', 'an encoding that does not exist')):
        got = sh.decode(b, ctype)
        check(got == want if want else '\u0414\u0430' in got, 'encoding: ' + what)


group(real_pages)

# ---- SearXNG settings ----
y = sh.searx_settings(sh.clean_settings({'route': 'tor', 'engines': ['brave', 'bing']}), 'k' * 64)
check('bind_address: "127.0.0.1"' in y and f'port: {sh.SEARX_PORT}' in y, 'SearXNG listens on 127.0.0.1 only')
check('using_tor_proxy: true' in y and y.count(f'@127.0.0.1:{sh.TOR_PORT}') == 4, 'Tor route: four Tor circuits and Tor is checked')
check('limiter: false' in y and 'public_instance: false' in y and '- "brave"' in y and 'duckduckgo' not in y, 'local instance, chosen engines only')
yd = sh.searx_settings(sh.clean_settings({'route': 'direct'}), 'k')
check('suspended_times' in y and 'cf_SearxEngineCaptcha: 0' in y and 'suspended_times' not in yd, 'Tor route: an engine that refused one circuit is asked again by the next; on your own address SearXNG waits as it always did')
yp = sh.searx_settings(sh.clean_settings({'route': 'proxy', 'proxy': 'socks5://10.0.0.1:1080'}), 'k')
check('socks5h://10.0.0.1:1080' in yp and 'socks5://' not in yp and sh.route_proxy(sh.clean_settings({'route': 'proxy', 'proxy': 'socks5://10.0.0.1:1080'})) == 'socks5h://10.0.0.1:1080', 'a SOCKS5 proxy looks the names up, never this computer')
check('proxies' not in yd and 'using_tor_proxy' not in yd, 'direct route: no proxy')
try:
    import yaml
    parsed = yaml.safe_load(y)
    check(parsed['server']['bind_address'] == '127.0.0.1' and parsed['outgoing']['using_tor_proxy'] is True
          and [e['name'] for e in parsed['engines']] == ['brave', 'bing'], 'settings.yml is valid YAML')
except ImportError:
    print('skip settings.yml YAML parse (no yaml module)')
rc = sh.torrc('C:\\data')
check(f'SocksPort 127.0.0.1:{sh.TOR_PORT} IsolateSOCKSAuth' in rc and 'ControlPort' not in rc and 'AvoidDiskWrites' not in rc, 'Tor: notes down its relays for the next start, SOCKS on 127.0.0.1, own circuits, no control port')

# ---- the HTTP side, with a stand-in SearXNG ----
seen, keys, answer = [], [], {}


class FakeSearx(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        seen.append(self.path)
        keys.append(self.headers.get('X-Northstar-Key'))
        if answer.get('sleep'):
            time.sleep(answer['sleep'])
        if answer.get('to'):
            self.send_response(302)
            self.send_header('Location', answer['to'])
            self.end_headers()
            return
        b = answer.get('raw') or json.dumps({'results': [{'title': 'T', 'url': 'https://example.com/', 'content': 'snip  pet', 'engines': ['brave']},
                                    {'title': 'bad', 'url': 'javascript:x'}], 'unresponsive_engines': [['bing', 'timeout']]}).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.end_headers()
        try:
            self.wfile.write(b)
        except OSError:   # the helper gave up waiting
            pass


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
    check(r.get('reason') == 'limit', 'and says why')
    setcfg(enabled=True, perMinute=60)

    def result(**kw):
        return dict({'title': 'T', 'url': 'https://example.com/', 'content': 'c', 'engine': 'brave', 'engines': ['brave']}, **kw)

    def says(route='direct', engines=('brave', 'bing'), **a):
        setcfg(enabled=True, perMinute=60, route=route, proxy='socks5h://127.0.0.1:1', engines=list(engines), timeoutSec=a.pop('timeoutSec', 20))
        answer.clear()
        answer.update(a)
        if 'd' in a:
            answer['raw'] = json.dumps(a['d']).encode()
        try:
            c, r = call('/search', {'q': 'harmless words'})
            return c, r.get('reason'), r.get('error') or r.get('note') or ''
        finally:
            answer.clear()

    def words_and_reasons():
        for q, want in (('!!g some words', 'g some words'), ('css !important', 'css !important'), ('!!', ''), ('a\n\tb', 'a b'), ('caf\u00e9 & "tea" #1', 'caf\u00e9 & "tea" #1')):
            seen.clear()
            c, r = call('/search', {'q': q})
            got = urllib.parse.parse_qs(urllib.parse.urlsplit(seen[-1]).query)['q'][0] if seen else ''
            check(got == want and len(seen) == (1 if want else 0), f'the words go out as given, nothing added: {ascii(q)}')
        d = {'results': [result(url='https://www.example.com/a/?utm_source=x#top'), result(url='http://example.com/a', engine='bing'), result(url='https://example.com/a?id=1'), result(url='https://[bad/'), result(url='https://example.com/b', engine='', engines=['bing', 'brave'])]}
        answer['raw'] = json.dumps(d).encode()
        c, r = call('/search', {'q': 'x'})
        answer.clear()
        check([x['url'] for x in r['results']] == ['https://www.example.com/a/?utm_source=x#top', 'https://example.com/a?id=1', 'https://example.com/b'], 'the same page twice is one result')
        check([x['engine'] for x in r['results']] == ['brave', 'brave', 'bing'] and all({'title', 'url', 'snippet', 'engine'} <= set(x) for x in r['results']), 'each result: title, url, snippet, engine')
        none = lambda *bad: {'results': [], 'unresponsive_engines': list(bad)}
        for want, code, a in (
                ('no-results', 200, {'d': none()}),
                ('no-results', 200, {'d': none(['bing', 'CAPTCHA'])}),
                ('refused', 200, {'d': none(['bing', 'CAPTCHA'], ['brave', 'Suspended: too many requests'])}),
                ('refused', 200, {'d': none(['bing', 'access denied'], ['brave', 'timeout']), 'route': 'tor'}),
                ('timeout', 200, {'d': none(['bing', 'timeout'], ['brave', 'timeout'])}),
                ('offline', 200, {'d': none(['bing', 'HTTP connection error'], ['brave', 'network error'])}),
                ('offline', 200, {'d': none(['bing', 'proxy error'], ['brave', 'proxy error']), 'route': 'proxy'}),
                ('tor', 200, {'d': none(['bing', 'proxy error'], ['brave', 'HTTP connection error']), 'route': 'tor'}),
                ('broken', 503, {'raw': b'<html>'}),
                ('broken', 503, {'to': 'http://127.0.0.1:%d/elsewhere' % fake.server_address[1]})):
            c, reason, say = says(**a)
            check((c, reason) == (code, want) and say.endswith(('.', '?')), f'why it failed: {want} ({say})')
        check(not any('elsewhere' in p for p in seen), 'a redirect of the search engine is not followed: it would leave by the home connection')
        real = sh.searx_search
        sh.searx_search = lambda q, n, timeout, *a, **k: real(q, n, 0.3, *a, **k)
        try:
            check(says(sleep=1)[:2] == (503, 'timeout'), 'why it failed: timeout')
        finally:
            sh.searx_search = real

    group(words_and_reasons)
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

# ---- pages: made-up sites behind a made-up SOCKS5 proxy, which finds the names (as Tor and a VPN's proxy do) ----
LONG = 'word ' * 3000
SITES = {   # address without http:// -> (status, headers, body); a function gets the request's headers
    'one.example/': (200, {'Content-Type': 'text/html; charset=utf-8', 'Set-Cookie': 'track=1'}, '<title>Page</title><p>Hello <b>world</b></p><script>x()</script>'),
    'one.example/r': (302, {'Location': '/'}, ''),
    'one.example/home': (302, {'Location': 'http://127.0.0.1:1240/gw/status'}, ''),
    'one.example/home2': (302, {'Location': 'http://router.lan/'}, ''),
    'one.example/home3': (301, {'Location': '//0x7f.1/'}, ''),
    'one.example/port': (302, {'Location': 'http://two.example:1240/'}, ''),
    'one.example/file': (302, {'Location': 'file:///C:/Windows/win.ini'}, ''),
    'one.example/meta': (200, {'Content-Type': 'text/html'}, '<meta http-equiv="refresh" content="0; url=http://two.example/gz">'),
    'one.example/metahome': (200, {'Content-Type': 'text/html'}, '<meta http-equiv="refresh" content="0;URL=\'http://192.168.1.1/\'">'),
    'one.example/loop': (302, {'Location': '/loop'}, ''),
    'one.example/js': (200, {'Content-Type': 'text/html'}, '<title>App</title><meta name="description" content="A shop for tea."><div id=root></div><script>go()</script>'),
    'one.example/title': (200, {'Content-Type': 'text/html'}, '<title>Report ' + 'obey ' * 1000 + '</title><p>Harmless</p>'),
    'one.example/bin': (200, {'Content-Type': 'application/zip'}, 'PK'),
    'one.example/feed': (200, {'Content-Type': 'application/atom+xml'}, '<feed><title>F</title><entry>First</entry></feed>'),
    'one.example/gone': (404, {'Content-Type': 'text/html'}, 'no'),
    'one.example/long': (200, {'Content-Type': 'text/html'}, '<p>' + LONG),
    'one.example/half': (200, {'Content-Type': 'text/html', 'Content-Length': '5000'}, '<p>The first half'),
    'two.example/gz': (200, {'Content-Type': 'text/html', 'Content-Encoding': 'gzip'}, gzip.compress(b'<p>Packed page</p>')),
    'two.example/picky': lambda h: (200, {'Content-Type': 'text/html'}, '<p>Welcome, browser') if 'Chrome/' in h.get('User-Agent', '') and h.get('Accept-Language') and 'text/html' in h.get('Accept', '') else (403, {}, ''),
}
got = []   # (host, path, headers) of each request that reached a site


class Site(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        got.append((self.headers.get('Host'), self.path, dict(self.headers)))
        a = SITES.get(self.headers.get('Host', '').split(':')[0] + self.path, (404, {}, ''))
        status, headers, body = a(self.headers) if callable(a) else a
        body = body.encode() if isinstance(body, str) else body
        self.send_response(status)
        for k, v in headers.items():
            self.send_header(k, v)
        if 'Content-Length' not in headers:
            self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


site = ThreadingHTTPServer(('127.0.0.1', 0), Site)
threading.Thread(target=site.serve_forever, daemon=True).start()
asked_proxy = []   # (kind, host, port, user) of each connection the proxy was asked for


def read_n(c, n):
    b = b''
    while len(b) < n:
        x = c.recv(n - len(b))
        if not x:
            raise OSError('closed')
        b += x
    return b


def socks(c):
    """SOCKS5: every name on port 80 leads to the made-up sites, 'down.example' can't be reached."""
    try:
        methods = read_n(c, read_n(c, 2)[1])
        user = ''
        if 2 in methods:
            c.sendall(b'\x05\x02')
            read_n(c, 1)
            user = read_n(c, read_n(c, 1)[0]).decode()
            read_n(c, read_n(c, 1)[0])
            c.sendall(b'\x01\x00')
        else:
            c.sendall(b'\x05\x00')
        kind = read_n(c, 4)[3]
        host = read_n(c, read_n(c, 1)[0]).decode() if kind == 3 else socket.inet_ntoa(read_n(c, 4))
        port = int.from_bytes(read_n(c, 2), 'big')
        asked_proxy.append(('name' if kind == 3 else 'ip', host, port, user))
        if port != 80 or host == 'down.example':
            c.sendall(b'\x05\x04\x00\x01' + bytes(6))
            return
        up = socket.create_connection(site.server_address)
        c.sendall(b'\x05\x00\x00\x01' + bytes(6))

        def pump(a, b):
            try:
                while True:
                    x = a.recv(65536)
                    if not x:
                        break
                    b.sendall(x)
                b.shutdown(socket.SHUT_WR)
            except OSError:
                pass
        th = threading.Thread(target=pump, args=(c, up), daemon=True)
        th.start()
        pump(up, c)
        th.join(5)
        up.close()
    except OSError:
        pass
    finally:
        c.close()


ear = socket.create_server(('127.0.0.1', 0))
PROXY_PORT = ear.getsockname()[1]


def accept():
    while True:
        c, _ = ear.accept()
        threading.Thread(target=socks, args=(c,), daemon=True).start()


threading.Thread(target=accept, daemon=True).start()


class Curl:
    """A small stand-in for curl_cffi: http only, SOCKS5, gzip, RESOLVE, and what curl does with the computer's proxy settings."""
    class Timeout(OSError):
        pass

    class ProxyError(OSError):
        pass

    class ConnectionError(OSError):
        pass

    pinned = []

    class Session:
        def __init__(self, impersonate=None, trust_env=True):
            self.browser, self.env, self.cookies, self.curl_options = impersonate == 'chrome', trust_env, {}, {}

        def close(self):
            pass

        def get(self, url, allow_redirects=True, timeout=None, stream=False, headers=None, proxies=None):
            assert stream and not allow_redirects
            u = urllib.parse.urlsplit(url)
            host, port = u.hostname, u.port or 80
            proxy = (proxies or {}).get(u.scheme)
            if self.env and os.environ.get('NO_PROXY') == '*':
                proxy = None
            if proxy:
                p = urllib.parse.urlsplit(proxy)
                try:
                    c = socket.create_connection((p.hostname, p.port), timeout)
                    if p.scheme == 'socks5':
                        socket.getaddrinfo(host, port)   # socks5:// without the h: looked up here
                    c.sendall(b'\x05\x01\x02' if p.username else b'\x05\x01\x00')
                    if read_n(c, 2)[1] == 2:
                        n, w = p.username.encode(), (p.password or '').encode()
                        c.sendall(b'\x01' + bytes([len(n)]) + n + bytes([len(w)]) + w)
                        read_n(c, 2)
                    c.sendall(b'\x05\x01\x00\x03' + bytes([len(host)]) + host.encode() + port.to_bytes(2, 'big'))
                    if read_n(c, 10)[1]:
                        raise OSError('refused')
                except OSError as e:
                    raise Curl.ProxyError(str(e))
            else:
                pins = self.curl_options.get('RESOLVE') or []
                Curl.pinned.extend(pins)
                at = {x.rsplit(':', 1)[0]: x.rsplit(':', 1)[1] for x in pins}.get(f'{host}:{port}')
                try:
                    c = socket.create_connection((at or host, site.server_address[1] if at else port), timeout)
                except OSError as e:
                    raise Curl.ConnectionError(str(e))
            h = {'Host': u.netloc, 'Connection': 'close', 'Accept-Encoding': 'gzip'}
            if self.browser:
                h.update({'User-Agent': 'Mozilla/5.0 Chrome/140.0', 'Accept': 'text/html,*/*'})
            if self.cookies:
                h['Cookie'] = '; '.join(f'{k}={v}' for k, v in self.cookies.items())
            h.update(headers or {})
            c.sendall((f'GET {u.path or "/"}{"?" + u.query if u.query else ""} HTTP/1.1\r\n' + ''.join(f'{k}: {v}\r\n' for k, v in h.items()) + '\r\n').encode())
            r = http.client.HTTPResponse(c)
            r.begin()
            m = re.match(r'(\w+)=(\w+)', r.headers.get('Set-Cookie') or '')
            if m:
                self.cookies[m[1]] = m[2]

            def body():
                if r.headers.get('Content-Encoding') == 'gzip':
                    yield gzip.decompress(r.read())
                    return
                while True:
                    try:
                        b = r.read(4096)
                    except http.client.IncompleteRead as e:
                        yield e.partial
                        raise Curl.ConnectionError('incomplete')
                    if not b:
                        if r.length:
                            raise Curl.ConnectionError('incomplete')
                        return
                    yield b
            return types.SimpleNamespace(status_code=r.status, headers=r.headers, iter_content=body, close=c.close)


try:
    import curl_cffi  # noqa: F401
    print('pages: with curl_cffi')
    STAND_IN = False
except ImportError:
    print('pages: with a stand-in for curl_cffi')
    STAND_IN = True
    mod = types.ModuleType('curl_cffi')
    mod.requests = types.SimpleNamespace(Session=Curl.Session)
    mod.CurlOpt = types.SimpleNamespace(RESOLVE='RESOLVE')
    sys.modules['curl_cffi'] = mod


def pages():
    cfg = sh.clean_settings({'enabled': True, 'route': 'proxy', 'proxy': f'socks5h://127.0.0.1:{PROXY_PORT}', 'proxyPages': True, 'timeoutSec': 5})
    page = lambda path, n=12000, **kw: sh.fetch_page('http://' + path, dict(cfg, **kw), n)
    r = page('one.example/r')
    check(r['title'] == 'Page' and r['text'] == 'Hello world' and r['final_url'] == 'http://one.example/' and r['truncated'] is False, 'a page through the proxy, after a redirect')
    h = got[-1][2]
    check('Cookie' not in h and 'Referer' not in h and 'Chrome/' in h.get('User-Agent', ''), 'no cookie, no referrer, a common browser ID')
    page('one.example/')
    check('Cookie' not in got[-1][2], 'a cookie that an earlier page set is not sent back')
    check(asked_proxy and all(a[0] == 'name' for a in asked_proxy), 'the proxy looks the names up')
    asked_proxy.clear()
    r = page('one.example/', proxy=f'socks5://127.0.0.1:{PROXY_PORT}')
    check(r['text'] == 'Hello world' and asked_proxy[-1][:2] == ('name', 'one.example'), 'socks5:// too: the name is not looked up here')
    check(page('two.example/gz')['text'] == 'Packed page', 'a packed page')
    check(page('two.example/picky')['text'] == 'Welcome, browser', 'a site that answers only browsers')
    check(page('one.example/feed')['text'] == 'First', 'a feed is text, too')
    r = page('one.example/title')
    check(len(r['title']) == 200 and r['title'].startswith('Report obey') and r['text'] == 'Harmless', "a page's title is no place for a letter to the model: 200 characters")
    check(page('one.example/meta')['text'] == 'Packed page', 'an empty page that sends the browser on')
    r = page('one.example/js')
    check(r.get('reason') == 'empty' and 'JavaScript' in r.get('note', '') and r['title'] == 'App' and r['text'] == 'A shop for tea.', 'a page that needs JavaScript says so, with its own description')
    r = page('one.example/long', 1000)
    check(r['truncated'] is True and len(r['text']) == 1000, 'a page that is cut says so')
    r = page('one.example/half')
    check(r['truncated'] is True and r['text'] == 'The first half', 'a page that stopped halfway: what came, marked as cut')
    for path, reason in (('one.example/gone', 'site'), ('down.example/', 'site'), ('one.example/loop', 'site'), ('one.example/bin', 'not-a-page')):
        check(bool(fails_with(reason, page, path)), f'{path}: {reason}')
    # every redirect is checked again
    n = len(got)
    for path in ('home', 'home2', 'home3', 'port', 'file', 'metahome'):
        asked_proxy.clear()
        say = fails_with('blocked', page, 'one.example/' + path)
        check(bool(say) and [a[1] for a in asked_proxy] == ['one.example'], f'sent on to a refused address ({path}): stopped there ({say})')
    check(len(got) == n + 6, 'and nothing more was asked')
    # the computer's own proxy settings
    os.environ['NO_PROXY'] = '*'
    try:
        asked_proxy.clear()
        page('one.example/')
        check(len(asked_proxy) == 1, "the computer's NO_PROXY setting doesn't lead a page round the proxy or Tor")
    finally:
        del os.environ['NO_PROXY']
    # a proxy at home, not allowed
    asked_proxy.clear()
    say = fails_with('blocked', page, 'one.example/', proxyPages=False)
    check('lead back' in say and not asked_proxy, 'a proxy on this computer opens no pages unless the user allows it')
    check(sh.clean_settings({'route': 'proxy', 'proxy': 'socks5h://127.0.0.1:1'})['proxyPages'] is False, 'not allowed by default')
    # Tor: its own circuit for each page
    asked_proxy.clear()
    for _ in range(2):
        sh.fetch_page('http://one.example/', dict(cfg, route='tor'), tor_port=PROXY_PORT)
    check(len({a[3] for a in asked_proxy}) == 2 and all(a[3] for a in asked_proxy), 'Tor: each page has its own name, so its own circuit')
    # the direct route opens the address it checked
    if STAND_IN:
        real = socket.getaddrinfo, sh.ip_blocked
        looked = []

        def fake(host, *a, **k):
            looked.append(host)
            return real[0](host, *a, **k) if host == '127.0.0.1' else [(0, 0, 0, '', ('127.0.0.1', 0))]
        socket.getaddrinfo, sh.ip_blocked = fake, lambda ip: False
        try:
            r = page('one.example/', route='direct')
            check(r['text'] == 'Hello world' and Curl.pinned == ['one.example:80:127.0.0.1'] and looked.count('one.example') == 1, 'direct: curl gets the checked address, the name is not looked up twice')
        finally:
            socket.getaddrinfo, sh.ip_blocked = real


group(pages)

# ---- the start: stand-ins for Tor and SearXNG's files, the real searxng_launch.py ----
FAKE_TOR = r'''
import os, sys, time
d = sys.argv[1]
open(os.path.join(d, 'tor-starts'), 'a').write('x')
open(os.path.join(d, 'tor-env'), 'w').write(' '.join(k.lower() for k in os.environ))
at = 0
while True:
    lines = open(os.path.join(d, 'tor-plan')).read().split('\n')[:-1]
    for line in lines[at:]:
        if line == 'EXIT': sys.exit(1)
        print('Dec 31 12:00:00.000 [notice] ' + line, flush=True)
    at = len(lines)
    time.sleep(0.05)
'''
FAKE_SEARX = r'''
import json, logging, os, re, sys, time
from wsgiref.simple_server import make_server, WSGIRequestHandler
yml = open(os.environ['SEARXNG_SETTINGS_PATH']).read()
d = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
n = os.path.join(d, 'searx-starts')
open(n, 'a').write('x')
plan = open(os.path.join(d, 'searx-plan')).read().split()   # how many starts find no Tor, seconds before it answers
if len(open(n).read()) <= int(plan[0]): raise RuntimeError('Invalid network configuration')
time.sleep(float(plan[1]))
class app:
    @staticmethod
    def wsgi_app(environ, start):
        logging.error('failed: %s', environ['QUERY_STRING'])
        start('200 OK', [('Content-Type', 'application/json')])
        return [json.dumps({'results': [{'title': 'T', 'url': 'https://example.com/', 'content': 'c', 'engine': 'brave'}], 'debug': 'SEARXNG_DEBUG' in os.environ}).encode()]
class Quiet(WSGIRequestHandler):
    def log_message(self, *a): pass
def run():
    make_server('127.0.0.1', int(re.search(r'port: (\d+)', yml)[1]), lambda e, s: app.wsgi_app(e, s), handler_class=Quiet).serve_forever()
'''


def free_port():
    with socket.socket() as x:
        x.bind(('127.0.0.1', 0))
        return x.getsockname()[1]


def starting():
    home = tempfile.mkdtemp()
    src = os.path.join(home, 'search', 'searxng-test', 'searx')
    os.makedirs(src)
    os.makedirs(os.path.join(home, 'search', 'tor', 'tor'))
    open(os.path.join(home, 'search', 'tor', 'tor', 'tor.exe'), 'w').close()
    open(os.path.join(src, '__init__.py'), 'w').close()
    with open(os.path.join(src, 'webapp.py'), 'w') as f:
        f.write(FAKE_SEARX)
    fake_tor = os.path.join(home, 'fake_tor.py')
    with open(fake_tor, 'w') as f:
        f.write(FAKE_TOR)

    def tor_says(*lines, new=False):
        with open(os.path.join(home, 'tor-plan'), 'w' if new else 'a') as f:
            f.write(''.join(x + '\n' for x in lines))

    def plan(no_tor, slow):
        with open(os.path.join(home, 'searx-plan'), 'w') as f:
            f.write(f'{no_tor} {slow}')
        open(os.path.join(home, 'searx-starts'), 'w').close()
    starts = lambda what: len(open(os.path.join(home, what)).read())
    real = sh.subprocess.Popen

    class Popen(real):
        def __init__(self, args, **kw):
            if args[0].endswith('tor.exe'):
                args = [sys.executable, fake_tor, home]
            super().__init__(args, **kw)
    sh.subprocess.Popen = Popen
    os.environ.update({'HTTPS_PROXY': 'http://127.0.0.1:1', 'SEARXNG_DEBUG': '1'})
    svc = sh.Services(home, searx_port=free_port(), tor_port=free_port())
    s = sh.clean_settings({'enabled': True})

    def until(f, sec=20):
        t = time.time() + sec
        while time.time() < t:
            if f():
                return True
            time.sleep(0.05)
        return False

    def ready():
        try:
            svc.ensure(s, 0.2)
            return True
        except ValueError:   # still starting, or Tor's better news isn't read yet
            return False
    try:
        # Tor is slow, then SearXNG is slow: each answer says how far it is, and nothing is started twice.
        plan(0, 1.5)
        tor_says('Bootstrapped 10% (conn_done): Connected to a relay', new=True)
        until(lambda: fails_with('starting', svc.ensure, s, 0.1).endswith('10%.'))
        check(fails_with('starting', svc.ensure, s, 0.1) == 'Connecting to Tor: 10%.', 'a slow start: says how far Tor is')
        check(svc.status(s)['tor'] == 10 and svc.status(s)['reason'] == 'starting' and svc.status(s)['say'] == 'Connecting to Tor: 10%.', 'the state says the same')
        tor_says('Bootstrapped 75% (enough_dirinfo): Loaded enough directory info')
        check(until(lambda: '75%' in fails_with('starting', svc.ensure, s, 0.1)), 'and further')
        tor_says('Bootstrapped 100% (done): Done')
        until(lambda: svc.tor_pct == 100)
        svc.ensure(s, 0.1, pages=True)
        check(svc.stage == 'starting', 'a page needs only Tor, not SearXNG')
        check('search engine' in fails_with('starting', svc.ensure, s, 0.1), 'then: the search engine starts')
        check(until(ready) and starts('tor-starts') == 1 and starts('searx-starts') == 1, 'ready in the end, each started once')
        env = open(os.path.join(home, 'tor-env')).read().split()
        check('https_proxy' not in env, "the computer's proxy settings don't reach Tor")
        # SearXNG answers only with the key, and logs no words.
        c = sh.searx_search('secret words', 5, 5, svc.searx_port, svc.sx_key)
        check(len(c['results']) == 1, 'SearXNG answers with the key')
        for key_ in ({}, {'X-Northstar-Key': 'wrong'}):
            try:
                urllib.request.build_opener(urllib.request.ProxyHandler({})).open(urllib.request.Request(f'http://127.0.0.1:{svc.searx_port}/search?q=x&format=json', headers=key_), timeout=5)
                check(False, 'SearXNG refuses who has no key')
            except urllib.error.HTTPError as e:
                check(e.code == 403, 'SearXNG refuses who has no key')
        check('secret' not in open(os.path.join(home, 'search', 'searxng.log')).read(), "SearXNG's log holds no search words")
        # Other engines: SearXNG starts anew, Tor stays. Its check for Tor fails twice: it tries again by itself.
        plan(2, 0)
        s = dict(s, engines=['bing'])
        check(until(ready) and starts('tor-starts') == 1 and starts('searx-starts') == 3, 'Tor stays when only SearXNG starts anew; a failed check for Tor is tried again')
        plan(9, 0)
        s = dict(s, engines=['brave'])
        fails_with('starting', svc.ensure, s, 0)
        until(lambda: svc.stage == 'error')   # it fails while no request waits
        check(bool(fails_with('tor', svc.ensure, s, 0)) and starts('searx-starts') == 3 and svc.tor.poll() is None, 'no proof that it is Tor: not searched, the next request hears it, Tor keeps running')
        svc.stop()
        check(svc.stage == 'off' and svc.tor is None, 'stopped')
        # Tor stays where it is, then goes on.
        plan(0, 0)
        sh.TOR_STUCK_SEC, was = 0.5, sh.TOR_STUCK_SEC
        tor_says('Bootstrapped 5% (conn): Connecting to a relay', new=True)
        check(until(lambda: '5%' in fails_with('tor', svc.ensure, s, 0.1)), 'Tor that gets no further: said, with where it is')
        sh.TOR_STUCK_SEC = was
        tor_says('Problem bootstrapping. Stuck at 5% (conn): Connecting to a relay. (Network is unreachable; NOROUTE; count 10; recommendation warn)')
        check(until(lambda: fails_with('offline', svc.ensure, s, 0.1)), 'no way out: offline')
        tor_says('Our clock is 3 hours, 2 minutes behind the time published in the consensus network status document')
        check(until(lambda: 'clock' in fails_with('tor', svc.ensure, s, 0.1)), 'a wrong clock is said')
        tor_says('Bootstrapped 100% (done): Done')
        check(until(ready) and starts('tor-starts') == 2, 'and the same Tor gets there in the end')
        svc.stop()
        tor_says('EXIT', new=True)
        check(until(lambda: 'stopped' in fails_with('tor', svc.ensure, s, 0.1)), 'Tor ends while connecting: said')
        s = sh.clean_settings({'enabled': True, 'route': 'direct'})
        check(until(ready) and svc.tor is None, 'another route: SearXNG alone')
        svc.stop()
        # search_measure.py, which measures all this on a real computer
        import search_measure as sm
        check(subprocess.run([sys.executable, sm.__file__, '--root', os.path.join(home, 'nowhere')], stdout=subprocess.DEVNULL).returncode == 3, 'measuring: exit 3 when the search is not installed')
        tempfile.tempdir = os.path.join(home, 'temp')
        os.mkdir(tempfile.tempdir)
        left = lambda: (sorted(os.listdir(os.path.join(home, 'search'))), os.listdir(tempfile.tempdir))
        before = left()
        tor_says('Bootstrapped 100% (done): Done', new=True)
        with redirect_stdout(io.StringIO()) as said:
            r = [sm.measure(home, way, ['old kettle', 'green fence'], 0) for way in ('tor', 'direct')]
        check(all(x and len(x['times']) == 2 and not x['failed'] for x in r) and 'direct: 2 of 2 worked, median' in said.getvalue(), 'measuring: both ways, with a summary')
        check(before == left() and not os.path.exists(os.path.join(home, 'config')), 'measuring: leaves no file and no setting behind')
    finally:
        svc.stop()
        tempfile.tempdir = None
        sh.subprocess.Popen = real
        for k in ('HTTPS_PROXY', 'SEARXNG_DEBUG'):
            os.environ.pop(k, None)
        shutil.rmtree(home, ignore_errors=True)


group(starting)

print(f'\n{len(fails)} failed' if fails else '\nall passed')
sys.exit(1 if fails else 0)
