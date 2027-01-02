"""Northstar private web search helper (off until the user turns on Private web search).

Runs in <Engine>\\search\\.venv (made by tools\\setup-search.ps1), started by the gateway (gw\\search.ps1) on the first
search and stopped by itself after the idle time in config\\search.json. It:
  - starts Tor (route "tor") and SearXNG (a metasearch engine, AGPL-3.0, run unmodified by searxng_launch.py), both on
    127.0.0.1 only, and stops them with itself;
  - answers the gateway on 127.0.0.1:8890: POST /search {q, n}, POST /fetch {url, max_chars}, GET /status, POST /stop.
    Every request must carry the key in <Engine>\\secrets\\search-helper-key.txt (header X-Northstar-Key), which this
    helper writes at each start: with Code's agent user set up, the agent can't read the Northstar folder, so it can't
    call this directly (it goes through the gateway, which checks the user's switches). SearXNG takes a key of its own,
    new at each start (searxng_launch.py checks it). Tor's SOCKS port can't: Tor has no password for it, a name and
    password there only pick the circuit. So another program on this computer could go out through Tor while it runs.
Pages are fetched with no cookies (a fresh session each time), no JavaScript, no referrer and a common browser's
headers, through the same route as the searches; each page gets its own Tor circuit. The words go out as they come:
nothing is added, and they are never logged. No search and no page is kept on disk.
An answer that isn't a result has "error" (a plain sentence) and "reason", one word:
  search  starting (ask again, "starting": true), no-results, refused (by the search engines), offline, tor, timeout,
          broken (something on this computer: not installed, a port that is taken)
  page    starting, tor, blocked (an address that isn't opened), timeout, site (it can't be reached or refused),
          not-a-page, empty (no text without JavaScript), broken
  both    off, limit (too many a minute), empty (nothing was asked)
Standard library plus curl_cffi (already one of SearXNG's requirements).

  python -I search_helper.py --root C:\\Northstar\\Engine             # serve (the gateway runs this)
  python -I search_helper.py --root C:\\Northstar\\Engine --selftest  # setup-search.ps1: one search + one page, then exit
"""
import argparse
import atexit
import collections
import hmac
import html.parser
import http.client
import ipaddress
import json
import os
import re
import secrets
import socket
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HELPER_PORT = 8890   # this helper (the gateway calls it)
SEARX_PORT = 8891    # SearXNG
TOR_PORT = 9052      # Tor's SOCKS port (not 9050/9150, so a Tor you run yourself keeps its own)

# Engines the page may offer. Each is a SearXNG engine name; the default list is the first three. Wikipedia and
# Wikidata are left out: SearXNG sends them a contact address, which would name you.
ENGINES = ['duckduckgo', 'brave', 'bing', 'google', 'qwant', 'stackoverflow', 'github', 'mdn', 'pypi']
DEFAULTS = {'enabled': False, 'route': 'tor', 'proxy': '', 'proxyPages': False, 'preview': True, 'fetch': True, 'chatPages': 2,
            'engines': ENGINES[:3], 'idleStopMin': 15, 'timeoutSec': 20, 'perMinute': 10}
ROUTES = ('tor', 'proxy', 'direct')
FETCH_MAX_BYTES = 2 * 1024 * 1024
FETCH_MAX_REDIRECTS = 5
TITLE_MAX = 200          # a title is text from outside like the rest: a name, and no place for a letter to the model
TEXT_TYPE = re.compile(r'(text/.+|application/(.+\+)?(xml|json))$')
TOR_STUCK_SEC = 120      # no step forward for this long: say so, instead of "still connecting"
SEARX_START_SEC = 120    # SearXNG's own time to start, whatever Tor needed (a slow disk takes long the first time)
ASK_AGAIN_SEC = 5        # how long one request waits for a start; then the answer says how far it is
# Proxy settings of the computer: they could send a page or a search another way than the route the user picked
# (NO_PROXY even goes round Tor), so neither this helper nor SearXNG and Tor get to see them.
PROXY_ENV = ('http_proxy', 'https_proxy', 'all_proxy', 'no_proxy')


class SearchError(ValueError):
    """What went wrong, as a sentence the gateway shows as is, with its one-word reason (see the top of this file)."""

    def __init__(self, say, reason, starting=False):
        super().__init__(say)
        self.reason, self.starting = reason, starting


# ---- settings -------------------------------------------------------------------------------------------------

def valid_proxy(p):
    """A proxy address for route "proxy": socks5h://, socks5://, http:// or https://, host and port, no path."""
    try:
        u = urllib.parse.urlsplit(p)
    except ValueError:
        return False
    return (u.scheme in ('socks5h', 'socks5', 'http', 'https') and bool(u.hostname) and bool(u.port)
            and u.path in ('', '/') and not u.query and not u.fragment)


def clean_settings(d):
    """search.json as read, with every unknown, missing or bad value replaced by its default."""
    s = dict(DEFAULTS)
    if not isinstance(d, dict):
        return s
    for k in ('enabled', 'preview', 'fetch', 'proxyPages'):
        if isinstance(d.get(k), bool):
            s[k] = d[k]
    if d.get('route') in ROUTES:
        s['route'] = d['route']
    if isinstance(d.get('proxy'), str) and (d['proxy'] == '' or valid_proxy(d['proxy'])):
        s['proxy'] = d['proxy']
    for k, lo, hi in (('chatPages', 0, 5), ('idleStopMin', 1, 240), ('timeoutSec', 5, 60), ('perMinute', 1, 60)):
        v = d.get(k)
        if isinstance(v, int) and not isinstance(v, bool) and lo <= v <= hi:
            s[k] = v
    if isinstance(d.get('engines'), list):
        e = [x for x in d['engines'] if x in ENGINES]
        if e:
            s['engines'] = list(dict.fromkeys(e))
    if s['route'] == 'proxy' and not s['proxy']:
        s['route'] = 'tor'   # no address given: the private default, never the home connection
    return s


def load_settings(root):
    try:
        with open(os.path.join(root, 'config', 'search.json'), encoding='utf-8-sig') as f:
            return clean_settings(json.load(f))
    except (OSError, ValueError):
        return dict(DEFAULTS)


def tor_proxy(port=TOR_PORT):
    """A Tor SOCKS address with a random name: Tor gives each name its own circuit (IsolateSOCKSAuth)."""
    return f'socks5h://{secrets.token_hex(6)}:x@127.0.0.1:{port}'


def user_proxy(s):
    """The user's proxy. socks5:// means that this computer looks each name up, which tells its DNS server where you go:
    socks5h:// leaves that to the proxy."""
    return re.sub(r'^socks5://', 'socks5h://', s['proxy'], flags=re.I)


def route_proxy(s, tor_port=TOR_PORT):
    if s['route'] == 'tor':
        return tor_proxy(tor_port)
    if s['route'] == 'proxy':
        return user_proxy(s)
    return None


SUSPENDS = ('SearxEngineAccessDenied', 'SearxEngineCaptcha', 'SearxEngineTooManyRequests', 'cf_SearxEngineCaptcha',
            'cf_SearxEngineAccessDenied', 'recaptcha_SearxEngineCaptcha')


def searx_settings(s, secret_key, port=SEARX_PORT, tor_port=TOR_PORT):
    """SearXNG's settings.yml: its defaults plus only what Northstar changes. YAML written by hand (no yaml module)."""
    q = lambda v: json.dumps(v)   # a JSON string is a valid YAML string
    tor = s['route'] == 'tor'
    lines = [
        '# Written by Northstar (tools\\search_helper.py) at each start. Edit config\\search.json, not this file.',
        'use_default_settings:',
        '  engines:',
        '    keep_only:',
        *[f'      - {q(e)}' for e in s['engines']],
        'general:',
        '  instance_name: "Northstar private search"',
        '  enable_metrics: false',
        'search:',
        '  safe_search: 0',
        '  autocomplete: ""',
        '  formats: [json]',
        # SearXNG leaves an engine that refused alone for an hour (CAPTCHA) up to 15 days. On Tor the next search goes out
        # by another circuit, so there each search asks again. On your own address its waiting times stay.
        *(['  suspended_times:', *[f'    {e}: 0' for e in SUSPENDS]] if tor else []),
        'server:',
        f'  port: {port}',
        '  bind_address: "127.0.0.1"',
        f'  secret_key: {q(secret_key)}',
        '  limiter: false',
        '  public_instance: false',
        '  image_proxy: false',
        'ui:',
        '  query_in_title: false',
        'outgoing:',
        f'  request_timeout: {6.0 if tor else 3.0}',
        f'  max_request_timeout: {min(float(s["timeoutSec"]), 15.0)}',
        f'  extra_proxy_timeout: {10 if tor else 0}',
    ]
    if s['route'] != 'direct':
        # Tor: four names, so SearXNG spreads its requests over four circuits.
        proxies = [tor_proxy(tor_port) for _ in range(4)] if tor else [user_proxy(s)]
        lines += ['  proxies:', '    all://:', *[f'      - {q(p)}' for p in proxies]]
    if tor:
        lines.append('  using_tor_proxy: true')   # SearXNG then refuses to search unless the traffic really goes out by Tor
    lines += ['engines:']
    for e in s['engines']:
        lines += [f'  - name: {q(e)}', '    disabled: false']
    return '\n'.join(lines) + '\n'


def torrc(data_dir, port=TOR_PORT):
    """No AvoidDiskWrites: with it Tor writes down which relays it uses only an hour later, and Windows ends it before
    that, so each start looked for new ones (slower, and less private). DormantCanceledByStartup: never start asleep."""
    return '\n'.join([
        '# Written by Northstar (tools\\search_helper.py). Tor for private web search only.',
        f'SocksPort 127.0.0.1:{port} IsolateSOCKSAuth',
        'SocksPolicy accept 127.0.0.1',
        'SocksPolicy reject *',
        'ClientOnly 1',
        'DormantCanceledByStartup 1',
        f'DataDirectory {data_dir}',
        'Log notice stdout',
    ]) + '\n'


# ---- addresses a page fetch may open ----------------------------------------------------------------------------

# Names that lead to this computer or the home network, and public name services that answer with the address written in
# the name (127.0.0.1.nip.io) or always with 127.0.0.1.
BLOCKED_NAMES = re.compile(r'(^|\.)(localhost|localdomain|local|internal|intranet|lan|home|corp|private|arpa|ts\.net|onion'
                           r'|nip\.io|sslip\.io|xip\.io|localtest\.me|lvh\.me|vcap\.me|lacolhost\.com|traefik\.me|local\.gd)$')
HOST_NAME = re.compile(r'[a-z0-9_-]{1,63}(\.[a-z0-9_-]{1,63})+')
AT_HOME = 'Addresses on this computer, your home network or your tailnet are not opened.'


def ip_blocked(ip):
    """True for every address that isn't on the open internet: loopback, private, link-local, carrier-grade NAT (100.64.0.0/10,
    Tailscale's), unique-local, multicast, reserved. IPv6 forms that carry an IPv4 address count as that one."""
    ip = ipaddress.ip_address(ip)
    if isinstance(ip, ipaddress.IPv6Address):
        n = int(ip)
        if ip.ipv4_mapped or n >> 32 in (0, 0x64ff9b << 64):   # ::ffff:a.b.c.d, ::a.b.c.d, 64:ff9b::a.b.c.d (NAT64)
            ip = ipaddress.IPv4Address(n & 0xffffffff)
        elif ip.sixtofour or ip.teredo or n >> 125 != 1:       # 2002::/16, 2001::/32, and all but 2000::/3
            return True
    return not ip.is_global or ip.is_multicast or ip.is_reserved


def open_address(url, resolve=False):
    """(address, pins): the address written the one plain way, so that what is checked here is what is opened, and with
    resolve=True (direct route) curl's "host:port:ip", so that the name can't lead elsewhere a moment later.
    On Tor and a proxy the name is looked up at the far end: never here, that would tell your DNS server where you go.
    Raises SearchError when it may not be opened."""
    def no(say=AT_HOME):
        return SearchError(say, 'blocked')
    try:
        u = urllib.parse.urlsplit(str(url).strip())
        host, port = u.hostname, u.port
    except ValueError:
        raise no('That is not a web address.')
    if u.scheme not in ('http', 'https'):
        raise no('Only http and https pages can be opened.')
    if not host:
        raise no('That address has no site name.')
    if '@' in u.netloc:
        raise no('Addresses with a user name or password are not opened.')
    ip = None
    try:
        ip = ipaddress.ip_address(host)
    except ValueError:
        try:
            host = host.encode('idna').decode('ascii').lower()   # full-width digits and dots become plain ones too
            host = host[:-1] if host.endswith('.') else host
            ip = ipaddress.ip_address(host)
        except ValueError:   # a name (UnicodeError is a ValueError)
            pass
    if ip:
        if '%' in host or ip_blocked(ip):
            raise no()
        host = f'[{ip}]' if ip.version == 6 else str(ip)
    else:
        # A last part of digits or 0x.. is another spelling of an IP address (127.1, 0x7f.1, 2130706433, 0177.0.0.1).
        if re.fullmatch(r'\d+|0x[0-9a-f]*', host.rsplit('.', 1)[-1]) or '.' not in host or BLOCKED_NAMES.search(host):
            raise no()
        if not HOST_NAME.fullmatch(host):
            raise no('That is not a web address.')
    if port not in (None, 80, 443):
        raise no('Only the usual web ports (80 and 443) are opened, so this address is not opened.')
    pins = []
    if resolve and not ip:
        p = port or (443 if u.scheme == 'https' else 80)
        try:
            found = list(dict.fromkeys(i[4][0] for i in socket.getaddrinfo(host, p, proto=socket.IPPROTO_TCP)))
        except (OSError, UnicodeError):
            raise SearchError(f"Couldn't find the site {host}.", 'site')
        if any(ip_blocked(a) for a in found):
            raise no('That name points to an address on this computer or your home network, so it is not opened.')
        pins = [f'{host}:{p}:' + ','.join(f'[{a}]' if ':' in a else a for a in found)]
    netloc = host + (f':{port}' if port else '')
    rest = (u.path or '/') + (f'?{u.query}' if u.query else '')
    return f'{u.scheme}://{netloc}' + re.sub(r'[\x00-\x20\x7f]', lambda m: f'%{ord(m[0]):02X}', rest), pins


def url_problem(url, resolve=False):
    """Why this address may not be opened, or '' when it may."""
    try:
        open_address(url, resolve)
        return ''
    except SearchError as e:
        return str(e)


def proxy_at_home(proxy):
    """Whether the proxy runs on this computer or in the home network (then it can reach what is there). Its own name is
    looked up here, as it is for each connection to it. A name that isn't found counts as at home."""
    host = urllib.parse.urlsplit(proxy).hostname or ''
    try:
        return any(ip_blocked(i[4][0]) for i in socket.getaddrinfo(host, None, proto=socket.IPPROTO_TCP))
    except (OSError, UnicodeError):
        return True


# ---- page text --------------------------------------------------------------------------------------------------

class _Text(html.parser.HTMLParser):
    """The text of a page. Forms and buttons count as text: many sites (ASP.NET) put the whole page into one form, and
    questions that fold open are buttons. <head> needs no skipping: all that may stand in it is skipped by itself, and
    </head> may be missing."""
    SKIP = {'script', 'style', 'noscript', 'svg', 'template', 'iframe', 'select'}
    BLOCK = {'p', 'div', 'br', 'li', 'tr', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'section', 'article', 'pre', 'blockquote',
             'table', 'ul', 'ol', 'dl', 'dt', 'dd', 'header', 'footer', 'nav', 'main', 'aside', 'hr', 'figcaption', 'form',
             'fieldset', 'details', 'summary', 'address', 'item', 'entry'}

    def __init__(self, skip=SKIP):
        super().__init__(convert_charrefs=True)
        self.leave_out, self.out, self.title, self.skip, self.in_title = skip, [], '', [], False
        self.about, self.refresh = '', ''   # the page's own description; where <meta http-equiv=refresh> leads

    def handle_starttag(self, tag, attrs):
        # As browsers do: a block ends an icon or a pick list that was never closed.
        if tag in self.BLOCK and self.skip and self.skip[-1] in ('svg', 'select'):
            self.skip.pop()
        self.in_title = tag == 'title' and not self.skip and not self.title.strip()   # not an icon's <title>
        if tag == 'meta' and not self.skip:
            self._meta({k: v or '' for k, v in attrs})
        elif tag in self.leave_out and not (tag == 'template' and any(k == 'shadowrootmode' for k, _ in attrs)):
            self.skip.append(tag)
        if tag in self.BLOCK:
            self.out.append('\n')
        elif tag in ('td', 'th'):
            self.out.append(' ')
        if tag in ('h1', 'h2', 'h3') and not self.skip:
            self.out.append('#' * int(tag[1]) + ' ')
        if tag == 'li' and not self.skip:
            self.out.append('- ')

    def _meta(self, a):
        if a.get('http-equiv', '').lower() == 'refresh':
            m = re.match(r'\s*(\d+)[\d.]*\s*[;,]\s*(?:url\s*=\s*)?["\']?([^"\']+)', a.get('content', ''), re.I)
            if m and int(m[1]) <= 10:
                self.refresh = m[2].strip()
        elif not self.about and (a.get('name') or a.get('property') or '').lower() in ('description', 'og:description'):
            self.about = ' '.join(a.get('content', '').split())

    def handle_endtag(self, tag):
        self.in_title = False
        if tag in self.skip:   # with all that was opened in it and never closed
            del self.skip[len(self.skip) - 1 - self.skip[::-1].index(tag):]
        if tag in self.BLOCK:
            self.out.append('\n')

    def handle_startendtag(self, tag, attrs):   # <br/>, <meta .../>; browsers read <div/> as <div>, and <svg/> is empty
        if tag not in self.leave_out and tag != 'title':
            self.handle_starttag(tag, attrs)

    def handle_data(self, data):
        if self.in_title:
            self.title += data
        elif not self.skip:
            self.out.append(data)

    @property
    def text(self):
        text = re.sub(r'[ \t\r\f\v\u00a0]+', ' ', ''.join(self.out))
        text = re.sub(r' *\n *', '\n', text)
        return re.sub(r'\n{3,}', '\n\n', text).strip()


def read_html(body, ctype='text/html'):
    """The page as _Text read it: .title, .text, .about, .refresh."""
    if 'html' not in ctype:   # a feed or other XML: its text may stand in CDATA
        body = re.sub(r'<!\[CDATA\[(.*?)\]\]>', r'\1', body, flags=re.S)
    body = re.sub(r'<!\[[^>]*>', '', body)   # Office's <![if ..]>: Python's parser gives up at an unknown one
    for skip in (_Text.SKIP, {'script', 'style'}):   # nothing left: something was never closed, or it is all in <noscript>
        p = _Text(skip)
        try:
            p.feed(body)
            p.close()
        except Exception:   # a broken page still gives what was read
            pass
        if p.text or p.refresh:
            break
    return p


def page_text(body, ctype):
    """(title, text) from a page's decoded body: HTML loses its markup, scripts and styles; other text stays."""
    if 'html' not in ctype and 'xml' not in ctype:
        return '', body.strip()
    p = read_html(body, ctype)
    return ' '.join(p.title.split()), p.text


# What browsers mean by these names (the web's own list of encodings).
CHARSETS = {'iso-8859-1': 'cp1252', 'latin-1': 'cp1252', 'latin1': 'cp1252', 'us-ascii': 'cp1252', 'ascii': 'cp1252',
            'iso-8859-9': 'cp1254', 'gb2312': 'gb18030', 'gbk': 'gb18030', 'x-gbk': 'gb18030', 'shift_jis': 'cp932',
            'shift-jis': 'cp932', 'x-sjis': 'cp932', 'windows-31j': 'cp932', 'euc-kr': 'cp949', 'ks_c_5601-1987': 'cp949'}


def decode(raw, ctype):
    for bom, enc in ((b'\xef\xbb\xbf', 'utf-8'), (b'\xff\xfe', 'utf-16-le'), (b'\xfe\xff', 'utf-16-be')):
        if raw.startswith(bom):
            return raw[len(bom):].decode(enc, 'replace')
    m = re.search(r'charset\s*=\s*["\']?([\w.:-]+)', ctype, re.I)
    enc = m.group(1) if m else None
    if not enc:
        m2 = re.search(rb'<meta[^>]+charset\s*=\s*["\']?([\w.:-]+)|^\s*<\?xml[^>]+encoding\s*=\s*["\']([\w.:-]+)', raw[:4096], re.I)
        enc = (m2.group(1) or m2.group(2)).decode('ascii', 'replace') if m2 else None
        if enc and enc.lower().startswith('utf-16'):   # it could be read as ASCII, so it isn't
            enc = 'utf-8'
    if not enc:   # it doesn't say: UTF-8 when it is that, else what browsers take
        try:
            return raw.decode('utf-8')
        except UnicodeDecodeError as e:
            enc = 'utf-8' if e.start >= len(raw) - 3 else 'cp1252'   # only its last character was cut in two
    try:
        return raw.decode(CHARSETS.get(enc.lower(), enc), 'replace')
    except (LookupError, UnicodeError):
        return raw.decode('utf-8', 'replace')


# ---- fetching ---------------------------------------------------------------------------------------------------

HOME_PROXY = ("Your proxy runs on this computer or in your home network, so a page's address could lead back there without this "
              'being seen: pages are not opened through it. Allow it under Private web search > Your own proxy, or pick another route.')


def fetch_page(url, s, max_chars=12000, guard=True, tor_port=TOR_PORT):
    """Open one page through the user's route and return {url, final_url, title, text, truncated}; truncated: the page was
    longer than what is here. A page without text has a note, too. Raises SearchError.

    What the address checks leave open: a proxy finds the name itself, so a public name could lead it to an address where
    it stands. Tor's exits stand elsewhere and refuse private addresses, and so does a proxy on the internet. One on this
    computer or in the home network could reach what is there, and a proxy doesn't tell which address it opened. So that
    one opens no pages unless the user allows it (proxyPages); then only the checks by name and address are left."""
    direct = s['route'] == 'direct'
    if guard:
        open_address(url)
        if s['route'] == 'proxy' and not s['proxyPages'] and proxy_at_home(s['proxy']):
            raise SearchError(HOME_PROXY, 'blocked')
    try:
        from curl_cffi import CurlOpt
        from curl_cffi import requests as creq
    except ImportError:
        raise SearchError('Private search is not installed completely (curl_cffi is missing): run tools\\setup-search.ps1 again.', 'broken')
    proxy = route_proxy(s, tor_port)
    timeout = s['timeoutSec']
    max_chars = max(500, min(max_chars, 40000))
    cur = url
    sess = creq.Session(impersonate='chrome', trust_env=False)   # a fresh session: no cookies from any earlier page
    try:
        for _ in range(FETCH_MAX_REDIRECTS + 1):
            pins = []
            if guard:
                cur, pins = open_address(cur, resolve=direct)   # each redirect again
            sess.curl_options = {CurlOpt.RESOLVE: pins} if pins else {}
            kw = {'allow_redirects': False, 'timeout': timeout, 'stream': True,
                  'headers': {'Accept-Language': 'en-US,en;q=0.9', 'DNT': '1'}}
            if proxy:
                kw['proxies'] = {'http': proxy, 'https': proxy}
            t0 = time.time()
            try:
                r = sess.get(cur, **kw)
            except Exception as e:   # timeouts, refused connections, Tor without a circuit
                raise page_failed(e)
            try:
                if r.status_code in (301, 302, 303, 307, 308) and r.headers.get('location'):
                    cur = urllib.parse.urljoin(cur, r.headers['location'])
                    continue
                if r.status_code >= 400:
                    raise SearchError(f'The site answered HTTP {r.status_code}.', 'site')
                ctype = (r.headers.get('content-type') or 'text/html').lower()
                kind = ctype.split(';')[0].strip()
                if not TEXT_TYPE.match(kind):
                    raise SearchError(f'That address is not a web page ({kind}).', 'not-a-page')
                raw, cut = bytearray(), False
                try:
                    for chunk in r.iter_content():
                        raw += chunk
                        if len(raw) > FETCH_MAX_BYTES or time.time() - t0 > 2 * timeout:
                            cut = True
                            del raw[FETCH_MAX_BYTES:]
                            break
                except Exception as e:   # it stopped halfway: what came is still worth reading
                    if not raw:
                        raise page_failed(e)
                    cut = True
            finally:
                r.close()
            body, note = decode(bytes(raw), ctype), ''
            if 'html' in kind or 'xml' in kind:
                p = read_html(body, kind)
                title, text = ' '.join(p.title.split())[:TITLE_MAX], p.text
                if not text and p.refresh:
                    cur = urllib.parse.urljoin(cur, p.refresh)
                    continue
                if not text:
                    text, note = p.about, 'This page shows its text only with JavaScript, which is off when pages are read privately.'
            else:
                title, text = '', body.strip()
            out = {'url': url, 'final_url': cur, 'title': title, 'text': text[:max_chars], 'truncated': cut or len(text) > max_chars}
            if note:
                out.update({'note': note, 'reason': 'empty'})
            return out
        raise SearchError('The page redirected too many times.', 'site')
    finally:
        sess.close()


def page_failed(e):
    kind = type(e).__name__
    if 'Timeout' in kind:
        return SearchError("The page didn't answer in time.", 'timeout')
    return SearchError(f"Couldn't open the page ({kind}).", 'site')


# ---- searching --------------------------------------------------------------------------------------------------

class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """SearXNG answers words like "!!g" with a redirect to that engine: followed here, the search would go out over the
    home connection."""
    def redirect_request(self, *a):
        return None


# To SearXNG on this computer: never through a system proxy, never on to another address.
LOCAL = urllib.request.build_opener(urllib.request.ProxyHandler({}), _NoRedirect)


def same_page(url):
    """The address without what doesn't change the page: for finding a result that two engines gave."""
    u = urllib.parse.urlsplit(url)
    q = '&'.join(x for x in u.query.split('&') if not re.match(r'utm_|(gclid|fbclid|msclkid)=', x))
    return (re.sub(r'^www\.', '', u.netloc.lower()), u.path.rstrip('/'), q)


def searx_search(q, n, timeout, port=SEARX_PORT, key=''):
    """One search through the local SearXNG. Returns {results: [{title, url, snippet, engine, engines}], unresponsive:
    [names], why: {name: SearXNG's words}}. Raises SearchError."""
    qs = urllib.parse.urlencode({'q': q, 'format': 'json', 'categories': 'general', 'language': 'all', 'safesearch': 0})
    req = urllib.request.Request(f'http://127.0.0.1:{port}/search?{qs}', headers={'X-Northstar-Key': key})
    try:
        with LOCAL.open(req, timeout=timeout) as r:
            d = json.loads(r.read().decode('utf-8', 'replace'))
    except (OSError, ValueError, http.client.HTTPException) as e:   # its text could hold the words: not passed on
        if isinstance(e, TimeoutError) or isinstance(getattr(e, 'reason', None), TimeoutError):
            raise SearchError("The search didn't answer in time. Nothing else was tried.", 'timeout')
        raise SearchError("The search engine on this computer didn't answer as it should. Nothing else was tried.", 'broken')
    out, seen = [], set()
    for it in d.get('results') or []:
        u = it.get('url') or ''
        if not u.startswith(('http://', 'https://')):
            continue
        try:
            page = same_page(u)
        except ValueError:
            continue
        if page in seen:
            continue
        seen.add(page)
        engines = [str(e) for e in (it.get('engines') or [])][:6]
        out.append({'title': ' '.join(str(it.get('title') or '').split())[:TITLE_MAX], 'url': u[:2000],
                    'snippet': ' '.join(str(it.get('content') or '').split())[:600],
                    'engine': str(it.get('engine') or (engines[0] if engines else '')), 'engines': engines})
        if len(out) >= n:
            break
    bad = {str(x[0]): str(x[1]) if len(x) > 1 else '' for x in (d.get('unresponsive_engines') or []) if isinstance(x, (list, tuple)) and x}
    return {'results': out, 'unresponsive': list(bad), 'why': bad}


def no_results(why, asked, route):
    """(reason, sentence) for a search without results. why: what SearXNG says of each engine that didn't answer."""
    if len(why) < asked:   # at least one engine looked and found nothing
        some = f' {len(why)} of {asked} search engines did not answer.' if why else ''
        return 'no-results', 'No results.' + some
    said = [w.lower().replace('suspended: ', '') for w in why.values()]
    kinds = ['timeout' if w == 'timeout' else 'line' if re.search(r'connection|network|proxy|protocol|ssl', w) else 'refused' for w in said]
    most = max(('refused', 'timeout', 'line'), key=kinds.count)
    if most == 'timeout':
        return 'timeout', "The search engines didn't answer in time." + (' Tor is slow at times: try again.' if route == 'tor' else ' Try again.')
    if most == 'line':
        if route == 'tor':
            return 'tor', "The search engines couldn't be reached through Tor. Try again in a moment."
        return 'offline', ("The search engines couldn't be reached through your proxy. Check that it runs." if route == 'proxy'
                           else "The search engines couldn't be reached. Is this computer online?")
    if route == 'tor':
        return 'refused', 'The search engines refused Tor this time. Try again for a new route through Tor, or pick other engines.'
    return 'refused', 'The search engines refused this time. Try again later, or pick other engines.'


# ---- Tor and SearXNG, started on demand -------------------------------------------------------------------------

def port_open(port, host='127.0.0.1'):
    try:
        with socket.create_connection((host, port), timeout=0.5):
            return True
    except OSError:
        return False


def _kill_with_parent(proc):
    """Windows: put a child in a job that ends when this helper ends, even if it is killed."""
    if os.name != 'nt':
        return
    try:
        import ctypes
        from ctypes import wintypes
        k32 = ctypes.WinDLL('kernel32', use_last_error=True)
        if not hasattr(_kill_with_parent, 'job'):
            job = k32.CreateJobObjectW(None, None)

            class BASIC(ctypes.Structure):
                _fields_ = [('PerProcessUserTimeLimit', ctypes.c_int64), ('PerJobUserTimeLimit', ctypes.c_int64),
                            ('LimitFlags', wintypes.DWORD), ('MinimumWorkingSetSize', ctypes.c_size_t),
                            ('MaximumWorkingSetSize', ctypes.c_size_t), ('ActiveProcessLimit', wintypes.DWORD),
                            ('Affinity', ctypes.c_size_t), ('PriorityClass', wintypes.DWORD), ('SchedulingClass', wintypes.DWORD)]

            class IOC(ctypes.Structure):
                _fields_ = [(n, ctypes.c_uint64) for n in ('r', 'w', 'o', 'rb', 'wb', 'ob')]

            class EXT(ctypes.Structure):
                _fields_ = [('Basic', BASIC), ('Io', IOC), ('ProcessMemoryLimit', ctypes.c_size_t),
                            ('JobMemoryLimit', ctypes.c_size_t), ('PeakProcessMemoryUsed', ctypes.c_size_t),
                            ('PeakJobMemoryUsed', ctypes.c_size_t)]
            info = EXT()
            info.Basic.LimitFlags = 0x2000   # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            k32.SetInformationJobObject(job, 9, ctypes.byref(info), ctypes.sizeof(info))   # 9 = ExtendedLimitInformation
            _kill_with_parent.job = job
        k32.AssignProcessToJobObject(_kill_with_parent.job, wintypes.HANDLE(int(proc._handle)))
    except Exception:
        pass   # the idle stop and atexit still end it


def child_env(**more):
    """This computer's settings without its proxy ones (PROXY_ENV) and without SearXNG's own (they would outrank settings.yml)."""
    env = {k: v for k, v in os.environ.items() if k.lower() not in PROXY_ENV and not k.upper().startswith(('SEARXNG_', 'SEARX_'))}
    env.update(more)
    return env


def end(proc):
    if proc and proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(5)
        except subprocess.TimeoutExpired:
            proc.kill()


class Services:
    """Tor and SearXNG for the current settings. A start runs in its own thread: a request waits for it a moment, then says
    how far it is, so no request's patience can end a start that still moves. lock guards every field; news tells the
    waiting ones that something changed."""

    def __init__(self, root, searx_port=SEARX_PORT, children=True, tor_port=TOR_PORT, work=None):
        self.root, self.searx_port, self.tor_port, self.children = root, searx_port, tor_port, children
        self.dir = os.path.join(root, 'search')
        self.work = work or self.dir   # what is written at each start, and Tor's own notes (relays, guards), kept between starts
        self.lock = threading.RLock()
        self.news = threading.Condition(self.lock)
        self.tor = self.sx = None
        self.sx_key = ''           # what SearXNG wants to see in each request, new at each start
        self.key = None            # (route, proxy, engines) the children run or start for
        self.run = 0               # counts the starts: a thread of an earlier one stops when it sees another number
        self.stage, self.error, self.reason = 'off', '', ''
        self.untold = None         # when a start failed that no request has heard of yet
        self.tor_pct, self.tor_trouble, self.moved = 0, None, 0.0   # moved: when Tor last came further

    def status(self, s):
        with self.lock:
            tor = s['route'] == 'tor'
            out = {'stage': self.stage, 'error': self.error, 'reason': self.reason, 'route': s['route'],
                   'tor': self.tor_pct if tor else None, 'engines': s['engines']}
            if self.stage == 'starting':
                e = self._not_ready()
                out.update({'error': '' if e.starting else str(e), 'reason': e.reason, 'say': str(e)})
            return out

    def stop(self):
        with self.lock:
            self.run += 1
            end(self.sx)
            end(self.tor)
            self.tor = self.sx = self.key = None
            self.stage, self.error, self.reason, self.tor_pct = 'off', '', '', 0
            self.news.notify_all()

    # ---- the start, in its own thread
    def _begin(self, s, key):
        """Holding the lock. Tor stays when it still runs: it doesn't depend on the engines, and SearXNG can fail alone."""
        self.run += 1
        end(self.sx)
        self.sx = None
        if self.tor and (s['route'] != 'tor' or self.tor.poll() is not None):
            end(self.tor)
            self.tor = None
        self.key, self.stage, self.error, self.reason, self.moved = key, 'starting', '', '', time.monotonic()
        threading.Thread(target=self._start, args=(self.run, s), daemon=True).start()

    def _start(self, me, s):
        try:
            if s['route'] == 'tor':
                self._connect_tor(me)
            self._start_searx(me, s)
        except _Overtaken:
            return
        except Exception as e:
            if not isinstance(e, SearchError):   # a program that can't be started, a file that can't be written
                e = SearchError(f"Private search couldn't start on this computer ({type(e).__name__}).", 'broken')
            with self.lock:
                if me == self.run:
                    end(self.sx)
                    self.sx = None
                    self.stage, self.error, self.reason, self.untold = 'error', str(e), e.reason, time.monotonic()
                    self.news.notify_all()

    def _still(self, me):
        if me != self.run:
            raise _Overtaken()

    def _connect_tor(self, me):
        with self.lock:
            self._still(me)
            if not self.tor:
                self._spawn_tor()
            while self.tor_pct < 100:   # no time limit here: _not_ready says when it stays where it is, and Tor goes on
                if self.tor.poll() is not None:
                    self.tor = None
                    raise SearchError('Tor stopped while connecting. Your network may block Tor: pick another route in Private web search.', 'tor')
                self.news.wait(0.5)
                self._still(me)

    def _tor_exe(self):
        for p in (os.path.join(self.dir, 'tor', 'tor', 'tor.exe'), os.path.join(self.dir, 'tor', 'tor.exe')):
            if os.path.isfile(p):
                return p
        return None

    def _spawn_tor(self):
        exe = self._tor_exe()
        if not exe:
            raise SearchError('Tor is not installed: run tools\\setup-search.ps1.', 'broken')
        if port_open(self.tor_port):
            raise SearchError(f'Port {self.tor_port} on this computer is taken by another program, so Tor could not start.', 'broken')
        data = os.path.join(self.work, 'tor-data')
        os.makedirs(data, exist_ok=True)
        rc = os.path.join(self.work, 'torrc')
        with open(rc, 'w', encoding='utf-8') as f:
            f.write(torrc(data, self.tor_port))
        flags = 0x08000000 if os.name == 'nt' else 0   # CREATE_NO_WINDOW
        proc = subprocess.Popen([exe, '-f', rc], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=child_env(),
                                stdin=subprocess.DEVNULL, creationflags=flags, text=True, errors='replace')
        _kill_with_parent(proc)
        self.tor, self.tor_pct, self.tor_trouble = proc, 0, None

        def read():
            for line in proc.stdout:
                with self.lock:
                    if self.tor is proc:
                        self._heard(line)
            with self.lock:
                self.news.notify_all()   # Tor exited
        threading.Thread(target=read, daemon=True).start()

    def _heard(self, line):
        """One line of Tor's log: how far it is, or what is in its way (it says that only after several tries)."""
        m = re.search(r'Bootstrapped (\d+)%', line)
        if m:
            if int(m.group(1)) != self.tor_pct:
                self.moved = time.monotonic()
            self.tor_pct, self.tor_trouble = int(m.group(1)), None
            self.news.notify_all()
        elif 'Problem bootstrapping' in line and re.search(r'NOROUTE|unreachable', line, re.I):
            self.tor_trouble = SearchError(f'Tor has no way out ({self.tor_pct}%). Is this computer online?', 'offline')
        elif re.search(r'\bclock\b.*\b(behind|ahead|accurate|skew)|skewed time', line, re.I):
            self.tor_trouble = SearchError("This computer's clock is wrong, and Tor needs the right time. Set it in Windows: Date & time > Sync now.", 'tor')

    def _start_searx(self, me, s):
        launch = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'searxng_launch.py')
        src = None
        if os.path.isdir(self.dir):
            for name in sorted(os.listdir(self.dir)):
                if name.startswith('searxng-') and os.path.isfile(os.path.join(self.dir, name, 'searx', 'webapp.py')):
                    src = os.path.join(self.dir, name)
        if not src:
            raise SearchError('SearXNG is not installed: run tools\\setup-search.ps1.', 'broken')
        yml, log_file = os.path.join(self.work, 'settings.yml'), os.path.join(self.work, 'searxng.log')
        flags = 0x08000000 if os.name == 'nt' else 0
        # On Tor SearXNG first asks check.torproject.org whether it really goes out through Tor, for 10 s, and ends when no
        # answer came. A new circuit is slow at times: up to three tries, each with new ones.
        for left in ((2, 1, 0) if s['route'] == 'tor' else (0,)):
            with self.lock:
                self._still(me)
                if port_open(self.searx_port):
                    raise SearchError(f'Port {self.searx_port} on this computer is taken by another program, so SearXNG could not start.', 'broken')
                self.sx_key = secrets.token_urlsafe(32)
                with open(yml, 'w', encoding='utf-8') as f:
                    f.write(searx_settings(s, secrets.token_hex(32), self.searx_port, self.tor_port))
                with open(log_file, 'w', encoding='utf-8') as log:
                    # The key goes in the environment: other Windows users can't read that, and a command line they can.
                    sx = self.sx = subprocess.Popen([sys.executable, '-I', launch, '--src', src, '--settings', yml],
                                                    stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                                    creationflags=flags, env=child_env(NORTHSTAR_SEARX_KEY=self.sx_key))
                _kill_with_parent(sx)
            until = time.monotonic() + SEARX_START_SEC
            while time.monotonic() < until and sx.poll() is None:
                try:
                    req = urllib.request.Request(f'http://127.0.0.1:{self.searx_port}/healthz', headers={'X-Northstar-Key': self.sx_key})
                    with LOCAL.open(req, timeout=2) as r:
                        if r.status == 200:
                            with self.lock:
                                self._still(me)
                                self.stage = 'ready'
                                self.news.notify_all()
                                return
                except (OSError, http.client.HTTPException):
                    pass
                time.sleep(0.5)
                with self.lock:
                    self._still(me)
            if sx.poll() is None:
                raise SearchError("SearXNG didn't start within two minutes: see search\\searxng.log.", 'broken')
            with open(log_file, encoding='utf-8', errors='replace') as f:
                no_tor = s['route'] == 'tor' and re.search(r'Invalid network configuration|not using Tor', f.read())
            if not no_tor:
                raise SearchError('SearXNG stopped while starting: see search\\searxng.log.', 'broken')
            if not left:
                raise SearchError("Tor is connected, but it couldn't be confirmed that searches go out through it, so none was sent. Try again in a moment.", 'tor')

    # ---- what a request sees
    def _not_ready(self):
        """Holding the lock, while it starts: how far it is, or why it doesn't get further (then not "starting": who asks
        again and again stops, and Tor goes on trying by itself)."""
        if self.key and self.key[0] == 'tor' and self.tor_pct < 100:
            if self.tor_trouble:
                return self.tor_trouble
            if time.monotonic() - self.moved > TOR_STUCK_SEC:
                return SearchError(f"Tor doesn't get further than {self.tor_pct}%. Your network may block Tor, or be very slow: "
                                   'try again later, or pick another route in Private web search.', 'tor')
            return SearchError(f'Connecting to Tor: {self.tor_pct}%.', 'starting', True)
        return SearchError('Starting the search engine on this computer.', 'starting', True)

    def ensure(self, s, wait=ASK_AGAIN_SEC, pages=False):
        """Starts what the settings need, or again for other settings, and waits for it up to `wait` seconds. Raises
        SearchError while it isn't ready. pages: Tor is enough, without SearXNG."""
        with self.lock:
            if not self.children:
                self.stage = 'ready'
                return
            key = (s['route'], s['proxy'], tuple(s['engines']))

            def up(p):
                return p is not None and p.poll() is None

            def tor_ready():
                return s['route'] == 'tor' and up(self.tor) and self.tor_pct >= 100
            if pages and tor_ready():
                return
            if self.stage == 'error':   # it failed between two requests: whoever asks next hears why, before it is tried again
                keep = self.untold is not None and time.monotonic() - self.untold < 60
            else:
                keep = self.stage == 'starting' or self.stage == 'ready' and up(self.sx) and (s['route'] != 'tor' or up(self.tor))
            if key != self.key or not keep:
                self._begin(s, key)
            until = time.monotonic() + wait
            while self.stage == 'starting' and self.key == key and not (pages and tor_ready()):
                left = until - time.monotonic()
                if left <= 0 or not self._not_ready().starting:
                    raise self._not_ready()
                self.news.wait(min(left, 0.5))
            if self.stage == 'error' and not (pages and tor_ready()):
                self.untold = None
                raise SearchError(self.error, self.reason)
            if self.key != key or self.stage == 'off':   # other settings, or Stop, while this one waited
                raise SearchError('Private search is starting anew.', 'starting', True)


class _Overtaken(Exception):
    """A start that is no longer wanted: other settings, or Stop."""


# ---- the HTTP side ----------------------------------------------------------------------------------------------

class Limiter:
    def __init__(self):
        self.hits = collections.defaultdict(collections.deque)
        self.lock = threading.Lock()

    def ok(self, kind, per_minute):
        now = time.time()
        with self.lock:
            q = self.hits[kind]
            while q and now - q[0] > 60:
                q.popleft()
            if len(q) >= per_minute:
                return False
            q.append(now)
            return True


class App:
    def __init__(self, root, key, port=HELPER_PORT, searx_port=SEARX_PORT, children=True):
        self.root, self.key, self.port = root, key, port
        self.searx_port = searx_port
        self.svc = Services(root, searx_port, children)
        self.limits = Limiter()
        self.last = time.time()
        self.quit = threading.Event()

    def settings(self):
        return load_settings(self.root)

    def handle(self, method, path, body):
        """(status, dict) for one request that passed the key check."""
        try:
            return self.answer(method, path, body)
        except SearchError as e:
            out = {'error': str(e), 'reason': e.reason}
            if e.starting:
                out.update({'starting': True, 'stage': 'starting', 'tor': self.svc.tor_pct})
            return 400 if e.reason == 'blocked' else 502 if path == '/fetch' and e.reason in ('timeout', 'site', 'not-a-page') else 503, out

    def answer(self, method, path, body):
        s = self.settings()
        if method == 'GET' and path == '/status':
            return 200, self.svc.status(s)
        if method == 'POST' and path == '/stop':
            self.quit.set()
            return 200, {'ok': True}
        self.last = time.time()
        if not s['enabled']:
            return 409, {'error': 'Private web search is off. Turn it on in Chat or Code settings.', 'reason': 'off'}
        t0 = time.time()
        if method == 'POST' and path == '/search':
            q = plain_words(body.get('q'))
            if not q:
                return 400, {'error': 'Nothing to search for.', 'reason': 'empty'}
            self.svc.ensure(s)   # before the count: asking again while it starts is not a search
            if not self.limits.ok('search', s['perMinute']):
                return 429, {'error': f'Too many searches: at most {s["perMinute"]} a minute (Private web search settings).', 'reason': 'limit'}
            n = body.get('n') if isinstance(body.get('n'), int) else 8
            r = searx_search(q, max(1, min(n, 10)), s['timeoutSec'] + 5, self.searx_port, self.svc.sx_key)
            why = r.pop('why')
            r.update({'route': s['route'], 'ms': int((time.time() - t0) * 1000)})
            if not r['results']:
                r['reason'], r['note'] = no_results(why, len(s['engines']), s['route'])
            return 200, r
        if method == 'POST' and path == '/fetch':
            if not s['fetch']:
                return 409, {'error': 'Reading web pages is off in Private web search settings.', 'reason': 'off'}
            url = str(body.get('url') or '').strip()
            open_address(url)   # before anything starts (the direct route also checks the name's address later)
            if s['route'] == 'tor':
                self.svc.ensure(s, pages=True)   # pages use Tor too: start it if a search hasn't
            if not self.limits.ok('fetch', s['perMinute'] * 3):
                return 429, {'error': 'Too many pages at once. Try again in a minute.', 'reason': 'limit'}
            n = body.get('max_chars')
            r = fetch_page(url, s, n if isinstance(n, int) and n > 0 else 12000)
            r.update({'route': s['route'], 'ms': int((time.time() - t0) * 1000)})
            return 200, r
        return 404, {'error': 'not found'}

    def serve(self):
        app = self

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):   # never log requests: the address holds the search words
                pass

            def _send(self, code, obj):
                b = json.dumps(obj).encode('utf-8')
                self.send_response(code)
                self.send_header('Content-Type', 'application/json; charset=utf-8')
                self.send_header('Content-Length', str(len(b)))
                self.send_header('Cache-Control', 'no-store')
                self.end_headers()
                self.wfile.write(b)

            def _go(self, method):
                if self.headers.get('Host') != f'127.0.0.1:{app.port}' or self.headers.get('Origin'):
                    return self._send(403, {'error': 'refused'})   # web pages (DNS rebinding) never get in
                if not hmac.compare_digest(self.headers.get('X-Northstar-Key') or '', app.key):
                    return self._send(403, {'error': 'refused'})
                body = {}
                if method == 'POST':
                    n = int(self.headers.get('Content-Length') or 0)
                    if n > 65536:
                        return self._send(413, {'error': 'too big'})
                    try:
                        body = json.loads(self.rfile.read(n) or b'{}')
                    except ValueError:
                        return self._send(400, {'error': 'bad json'})
                    if not isinstance(body, dict):
                        body = {}
                code, obj = app.handle(method, self.path.split('?')[0], body)
                self._send(code, obj)

            def do_GET(self):
                self._go('GET')

            def do_POST(self):
                self._go('POST')

        srv = ThreadingHTTPServer(('127.0.0.1', self.port), H)
        srv.daemon_threads = True
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        while not self.quit.wait(5):
            if time.time() - self.last > self.settings()['idleStopMin'] * 60:
                break
        srv.shutdown()
        self.svc.stop()


def plain_words(q):
    """The words as they go out: only spaces tidied, and 400 characters at most. Nothing is ever added. "!!" before a word
    goes: to SearXNG it means "send me to that site instead of searching"."""
    q = ' '.join(re.sub(r'(?<!\S)!!+', '', str(q or '')).split())
    return q[:400]


def write_key(root):
    d = os.path.join(root, 'secrets')
    os.makedirs(d, exist_ok=True)
    key = secrets.token_urlsafe(32)
    tmp = os.path.join(d, 'search-helper-key.txt.tmp')
    with open(tmp, 'w', encoding='utf-8') as f:
        f.write(key)
    os.replace(tmp, os.path.join(d, 'search-helper-key.txt'))
    return key


def selftest(root):
    """For setup-search.ps1: start everything, one search, one page (on Tor: check.torproject.org says it is Tor)."""
    s = load_settings(root)
    s['enabled'], s['fetch'] = True, True
    svc = Services(root)
    atexit.register(svc.stop)
    try:
        print(f'route: {s["route"]}; starting (Tor can take some minutes the first time)...', flush=True)
        said = ''
        while True:
            try:
                svc.ensure(s, 2)
                break
            except SearchError as e:
                if not e.starting:
                    raise
                if str(e) != said:
                    said = str(e)
                    print('  ' + said, flush=True)
        r = searx_search('wikipedia', 5, 30, key=svc.sx_key)
        print(f'search: {len(r["results"])} results; engines that did not answer: {", ".join(r["unresponsive"]) or "none"}', flush=True)
        if s['route'] == 'tor':
            p = fetch_page('https://check.torproject.org/api/ip', s, 2000)
            ok = '"IsTor":true' in p['text'].replace(' ', '')
            print('page through Tor: ' + ('ok, check.torproject.org says this is Tor' if ok else 'NOT Tor: ' + p['text'][:200]), flush=True)
            if not ok:
                return 1
        else:
            p = fetch_page('https://example.com/', s, 500)
            print(f'page: ok ({p["title"]})', flush=True)
        if not r['results']:
            print('warning: ' + no_results(r['why'], len(s['engines']), s['route'])[1], flush=True)
        print('ok', flush=True)
        return 0
    except ValueError as e:
        print(f'error: {e}', flush=True)
        return 1
    finally:
        svc.stop()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--root', required=True)
    ap.add_argument('--selftest', action='store_true')
    a = ap.parse_args()
    root = os.path.abspath(a.root)
    if a.selftest:
        sys.exit(selftest(root))
    if port_open(HELPER_PORT):
        print(f'error: port {HELPER_PORT} is in use (the helper is probably running already)', flush=True)
        sys.exit(1)
    app = App(root, write_key(root))
    atexit.register(app.svc.stop)
    print('ok', flush=True)
    app.serve()


if __name__ == '__main__':
    main()
