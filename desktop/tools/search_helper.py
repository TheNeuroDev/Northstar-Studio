"""Northstar private web search helper (off until the user turns on Private web search).

Runs in <Engine>\\search\\.venv (made by tools\\setup-search.ps1), started by the gateway (gw\\search.ps1) on the first
search and stopped by itself after the idle time in config\\search.json. It:
  - starts Tor (route "tor") and SearXNG (a metasearch engine, AGPL-3.0, run unmodified by searxng_launch.py), both on
    127.0.0.1 only, and stops them with itself;
  - answers the gateway on 127.0.0.1:8890: POST /search {q, n}, POST /fetch {url, max_chars}, GET /status, POST /stop.
    Every request must carry the key in <Engine>\\secrets\\search-helper-key.txt (header X-Northstar-Key), which this
    helper writes at each start: with Code's agent user set up, the agent can't read the Northstar folder, so it can't
    call this directly (it goes through the gateway, which checks the user's switches).
Pages are fetched with no cookies (a fresh session each time), no JavaScript, no referrer and a common browser's
headers, through the same route as the searches; each search and page gets its own Tor circuit. Search words are
never logged. Nothing is cached on disk.
Standard library plus curl_cffi (already one of SearXNG's requirements).

  python -I search_helper.py --root C:\\Northstar\\Engine             # serve (the gateway runs this)
  python -I search_helper.py --root C:\\Northstar\\Engine --selftest  # setup-search.ps1: one search + one page, then exit
"""
import argparse
import atexit
import collections
import hmac
import html
import html.parser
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
DEFAULTS = {'enabled': False, 'route': 'tor', 'proxy': '', 'preview': True, 'fetch': True, 'chatPages': 2,
            'engines': ENGINES[:3], 'idleStopMin': 15, 'timeoutSec': 20, 'perMinute': 10}
ROUTES = ('tor', 'proxy', 'direct')
FETCH_MAX_BYTES = 2 * 1024 * 1024
FETCH_MAX_REDIRECTS = 5
TEXT_TYPES = ('text/html', 'application/xhtml+xml', 'text/plain', 'text/markdown', 'application/json', 'text/xml', 'application/xml')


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
    for k in ('enabled', 'preview', 'fetch'):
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


def tor_proxy():
    """A Tor SOCKS address with a random name: Tor gives each name its own circuit (IsolateSOCKSAuth)."""
    return f'socks5h://{secrets.token_hex(6)}:x@127.0.0.1:{TOR_PORT}'


def route_proxy(s):
    if s['route'] == 'tor':
        return tor_proxy()
    if s['route'] == 'proxy':
        return s['proxy']
    return None


def searx_settings(s, secret_key):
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
        'server:',
        f'  port: {SEARX_PORT}',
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
        proxies = [tor_proxy() for _ in range(4)] if tor else [s['proxy']]
        lines += ['  proxies:', '    all://:', *[f'      - {q(p)}' for p in proxies]]
    if tor:
        lines.append('  using_tor_proxy: true')   # SearXNG then refuses to search unless the traffic really goes out by Tor
    lines += ['engines:']
    for e in s['engines']:
        lines += [f'  - name: {q(e)}', '    disabled: false']
    return '\n'.join(lines) + '\n'


def torrc(data_dir):
    return '\n'.join([
        '# Written by Northstar (tools\\search_helper.py). Tor for private web search only.',
        f'SocksPort 127.0.0.1:{TOR_PORT} IsolateSOCKSAuth',
        'SocksPolicy accept 127.0.0.1',
        'SocksPolicy reject *',
        'ClientOnly 1',
        'AvoidDiskWrites 1',
        f'DataDirectory {data_dir}',
        'Log notice stdout',
    ]) + '\n'


# ---- addresses a page fetch may open ----------------------------------------------------------------------------

BLOCKED_NAMES = re.compile(r'(^|\.)(localhost|local|internal|intranet|lan|home|arpa|ts\.net|onion)$', re.I)


def ip_blocked(ip):
    ip = ipaddress.ip_address(ip)
    if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped:
        ip = ip.ipv4_mapped
    if ip in ipaddress.ip_network('100.64.0.0/10'):   # carrier-grade NAT: Tailscale's addresses
        return True
    return ip.is_private or ip.is_loopback or ip.is_link_local or ip.is_multicast or ip.is_reserved or ip.is_unspecified


def url_problem(url, resolve=False):
    """Why this address may not be opened, or '' when it may. resolve=True also looks the name up (direct route only:
    on Tor and a proxy the lookup happens there, and a local lookup would tell your DNS server the name)."""
    try:
        u = urllib.parse.urlsplit(url)
        host, port = u.hostname, u.port
    except ValueError:
        return 'That is not a web address.'
    if u.scheme not in ('http', 'https'):
        return 'Only http and https pages can be opened.'
    if not host:
        return 'That address has no site name.'
    if u.username or u.password:
        return 'Addresses with a user name or password are not opened.'
    try:
        if ip_blocked(host):
            return 'Addresses on this computer, your home network or your tailnet are not opened.'
        return ''   # a public IP address
    except ValueError:
        pass
    if '.' not in host or BLOCKED_NAMES.search(host.rstrip('.')):
        return 'Addresses on this computer, your home network or your tailnet are not opened.'
    if resolve:
        try:
            infos = socket.getaddrinfo(host, port or (443 if u.scheme == 'https' else 80), proto=socket.IPPROTO_TCP)
        except OSError:
            return f"Couldn't find the site {host}."
        if any(ip_blocked(i[4][0].split('%')[0]) for i in infos):
            return 'That name points to an address on this computer or your home network, so it is not opened.'
    return ''


# ---- page text --------------------------------------------------------------------------------------------------

class _Text(html.parser.HTMLParser):
    SKIP = {'script', 'style', 'noscript', 'svg', 'template', 'iframe', 'object', 'canvas', 'head', 'form', 'button', 'select'}
    BLOCK = {'p', 'div', 'br', 'li', 'tr', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'section', 'article', 'pre', 'blockquote',
             'table', 'ul', 'ol', 'dt', 'dd', 'header', 'footer', 'nav', 'main', 'aside', 'hr', 'figcaption'}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.out, self.title, self.skip, self.in_title = [], '', 0, False

    def handle_starttag(self, tag, attrs):
        if tag == 'title':
            self.in_title = True
        elif tag in self.SKIP:
            self.skip += 1
        if tag in self.BLOCK:
            self.out.append('\n')
        if tag in ('h1', 'h2', 'h3') and not self.skip:
            self.out.append('#' * int(tag[1]) + ' ')
        if tag == 'li' and not self.skip:
            self.out.append('- ')

    def handle_endtag(self, tag):
        if tag == 'title':
            self.in_title = False
        elif tag in self.SKIP and self.skip:
            self.skip -= 1
        if tag in self.BLOCK:
            self.out.append('\n')

    def handle_startendtag(self, tag, attrs):
        if tag in ('br', 'hr'):
            self.out.append('\n')

    def handle_data(self, data):
        if self.in_title:
            self.title += data
        elif not self.skip:
            self.out.append(data)


def page_text(body, ctype):
    """(title, text) from a page's decoded body: HTML loses its markup, scripts and styles; other text stays."""
    if 'html' not in ctype and 'xml' not in ctype:
        return '', body.strip()
    p = _Text()
    try:
        p.feed(body)
        p.close()
    except Exception:   # a broken page still gives what was read
        pass
    text = ''.join(p.out)
    text = re.sub(r'[ \t\r\f\v\u00a0]+', ' ', text)
    text = re.sub(r' *\n *', '\n', text)
    text = re.sub(r'\n{3,}', '\n\n', text).strip()
    return ' '.join(p.title.split()), text


def decode(raw, ctype):
    m = re.search(r'charset=([\w.-]+)', ctype, re.I)
    enc = m.group(1) if m else None
    if not enc and b'<meta' in raw[:4096].lower():
        m2 = re.search(rb'<meta[^>]+charset=["\']?([\w.-]+)', raw[:4096], re.I)
        enc = m2.group(1).decode('ascii', 'replace') if m2 else None
    try:
        return raw.decode(enc or 'utf-8', 'replace')
    except LookupError:
        return raw.decode('utf-8', 'replace')


# ---- fetching ---------------------------------------------------------------------------------------------------

def fetch_page(url, s, max_chars=12000, guard=True):
    """Open one page through the user's route and return {url, final_url, title, text, truncated}.
    Raises ValueError with a plain message the gateway shows as is."""
    if guard:
        why = url_problem(url, resolve=s['route'] == 'direct')
        if why:
            raise ValueError(why)
    try:
        from curl_cffi import requests as creq
    except ImportError:
        raise ValueError('Private search is not installed completely (curl_cffi is missing): run tools\\setup-search.ps1 again.')
    proxy = route_proxy(s)
    timeout = s['timeoutSec']
    cur = url
    sess = creq.Session(impersonate='chrome')   # a fresh session: no cookies from any earlier page
    try:
        for _ in range(FETCH_MAX_REDIRECTS + 1):
            if guard:
                why = url_problem(cur, resolve=s['route'] == 'direct')
                if why:
                    raise ValueError(why)
            kw = {'allow_redirects': False, 'timeout': timeout, 'stream': True,
                  'headers': {'Accept-Language': 'en-US,en;q=0.9', 'DNT': '1'}}
            if proxy:
                kw['proxies'] = {'http': proxy, 'https': proxy}
            try:
                r = sess.get(cur, **kw)
            except Exception as e:   # timeouts, refused connections, Tor without a circuit
                raise ValueError(f"Couldn't open the page ({type(e).__name__}).")
            try:
                if r.status_code in (301, 302, 303, 307, 308) and r.headers.get('location'):
                    cur = urllib.parse.urljoin(cur, r.headers['location'])
                    continue
                if r.status_code >= 400:
                    raise ValueError(f'The site answered HTTP {r.status_code}.')
                ctype = (r.headers.get('content-type') or 'text/html').lower()
                if not ctype.split(';')[0].strip().startswith(TEXT_TYPES):
                    raise ValueError(f'That address is not a web page ({ctype.split(";")[0]}).')
                raw, cut = bytearray(), False
                for chunk in r.iter_content():
                    raw += chunk
                    if len(raw) > FETCH_MAX_BYTES:
                        cut = True
                        del raw[FETCH_MAX_BYTES:]
                        break
            finally:
                r.close()
            title, text = page_text(decode(bytes(raw), ctype), ctype)
            max_chars = max(500, min(int(max_chars or 12000), 40000))
            trunc = cut or len(text) > max_chars
            return {'url': url, 'final_url': cur, 'title': title, 'text': text[:max_chars], 'truncated': trunc}
        raise ValueError('The page redirected too many times.')
    finally:
        sess.close()


def searx_search(q, n, timeout, port=SEARX_PORT):
    """One search through the local SearXNG. Returns {results: [{title, url, snippet, engines}], unresponsive: [...]}."""
    qs = urllib.parse.urlencode({'q': q, 'format': 'json', 'categories': 'general', 'language': 'all', 'safesearch': 0})
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))   # localhost: never through a system proxy
    with opener.open(f'http://127.0.0.1:{port}/search?{qs}', timeout=timeout) as r:
        d = json.loads(r.read().decode('utf-8', 'replace'))
    out = []
    for it in d.get('results') or []:
        u = it.get('url') or ''
        if not u.startswith(('http://', 'https://')):
            continue
        out.append({'title': str(it.get('title') or '')[:300], 'url': u[:2000],
                    'snippet': ' '.join(str(it.get('content') or '').split())[:600],
                    'engines': [str(e) for e in (it.get('engines') or [])][:6]})
        if len(out) >= n:
            break
    bad = [str(x[0]) for x in (d.get('unresponsive_engines') or []) if isinstance(x, (list, tuple)) and x]
    return {'results': out, 'unresponsive': bad}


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


class Services:
    """Tor and SearXNG for the current settings. One instance; every method holds the lock."""

    def __init__(self, root, searx_port=SEARX_PORT, children=True):
        self.root, self.searx_port, self.children = root, searx_port, children
        self.dir = os.path.join(root, 'search')
        self.lock = threading.RLock()
        self.tor = self.sx = None
        self.key = None            # (route, proxy, engines) the running children were started for
        self.want = None           # the same, for children still starting
        self.tor_done = threading.Event()
        self.stage, self.error, self.tor_pct = 'off', '', 0

    def status(self, s):
        return {'stage': self.stage, 'error': self.error, 'route': s['route'],
                'tor': self.tor_pct if s['route'] == 'tor' else None, 'engines': s['engines']}

    def stop(self):
        with self.lock:
            for p in (self.sx, self.tor):
                if p and p.poll() is None:
                    p.terminate()
                    try:
                        p.wait(5)
                    except subprocess.TimeoutExpired:
                        p.kill()
            self.tor = self.sx = None
            self.key, self.want, self.stage, self.tor_pct = None, None, 'off', 0

    def _tor_exe(self):
        for p in (os.path.join(self.dir, 'tor', 'tor', 'tor.exe'), os.path.join(self.dir, 'tor', 'tor.exe')):
            if os.path.isfile(p):
                return p
        return None

    def _spawn_tor(self):
        exe = self._tor_exe()
        if not exe:
            raise ValueError('Tor is not installed: run tools\\setup-search.ps1.')
        if port_open(TOR_PORT):
            raise ValueError(f'Port {TOR_PORT} on this computer is taken by another program, so Tor could not start.')
        data = os.path.join(self.dir, 'tor-data')
        os.makedirs(data, exist_ok=True)
        rc = os.path.join(self.dir, 'torrc')
        with open(rc, 'w', encoding='utf-8') as f:
            f.write(torrc(data))
        flags = 0x08000000 if os.name == 'nt' else 0   # CREATE_NO_WINDOW
        self.tor = subprocess.Popen([exe, '-f', rc], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                    stdin=subprocess.DEVNULL, creationflags=flags, text=True, errors='replace')
        _kill_with_parent(self.tor)
        self.tor_pct = 0
        done = self.tor_done = threading.Event()
        proc = self.tor

        def read():
            for line in proc.stdout:
                m = re.search(r'Bootstrapped (\d+)%', line)
                if m:
                    self.tor_pct = int(m.group(1))
                    if self.tor_pct >= 100:
                        done.set()
            done.set()   # Tor exited
        threading.Thread(target=read, daemon=True).start()

    def _wait_tor(self, deadline):
        while time.time() < deadline and not self.tor_done.wait(0.5):
            pass
        if self.tor.poll() is not None:
            raise ValueError('Tor stopped while connecting. Your network may block Tor: pick another route in Private web search.')
        if self.tor_pct < 100:
            raise ValueError(f'Tor is still connecting ({self.tor_pct}%). Try again in a moment.')

    def _start_searx(self, s, deadline):
        launch = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'searxng_launch.py')
        src = None
        if os.path.isdir(self.dir):
            for name in sorted(os.listdir(self.dir)):
                if name.startswith('searxng-') and os.path.isfile(os.path.join(self.dir, name, 'searx', 'webapp.py')):
                    src = os.path.join(self.dir, name)
        if not src:
            raise ValueError('SearXNG is not installed: run tools\\setup-search.ps1.')
        if port_open(self.searx_port):
            raise ValueError(f'Port {self.searx_port} on this computer is taken by another program, so SearXNG could not start.')
        yml = os.path.join(self.dir, 'settings.yml')
        with open(yml, 'w', encoding='utf-8') as f:
            f.write(searx_settings(s, secrets.token_hex(32)))
        flags = 0x08000000 if os.name == 'nt' else 0
        log = open(os.path.join(self.dir, 'searxng.log'), 'w', encoding='utf-8')
        self.sx = subprocess.Popen([sys.executable, '-I', launch, '--src', src, '--settings', yml],
                                   stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, creationflags=flags)
        _kill_with_parent(self.sx)
        while time.time() < deadline:
            if self.sx.poll() is not None:
                raise ValueError('SearXNG stopped while starting: see search\\searxng.log.')
            try:
                opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
                with opener.open(f'http://127.0.0.1:{self.searx_port}/healthz', timeout=2) as r:
                    if r.status == 200:
                        return
            except OSError:
                pass
            time.sleep(0.5)
        raise ValueError('SearXNG is still starting. Try again in a moment.')

    def ensure(self, s, wait):
        """Start what the settings need (or restart for changed settings); raises ValueError while not ready.
        A Tor that is still connecting for the same settings is waited for, not restarted."""
        with self.lock:
            if not self.children:
                self.stage = 'ready'
                return
            key = (s['route'], s['proxy'], tuple(s['engines']))
            tor_up = self.tor is not None and self.tor.poll() is None
            sx_up = self.sx is not None and self.sx.poll() is None
            if key == self.key and self.stage == 'ready' and sx_up and (s['route'] != 'tor' or tor_up):
                return
            deadline = time.time() + wait
            self.error = ''
            try:
                if not (s['route'] == 'tor' and tor_up and self.want == key and not sx_up):
                    self.stop()
                    self.want = key
                    if s['route'] == 'tor':
                        self._spawn_tor()
                self.stage = 'starting'
                if s['route'] == 'tor':
                    self._wait_tor(deadline)
                self._start_searx(s, deadline)
            except ValueError as e:
                if s['route'] == 'tor' and self.tor is not None and self.tor.poll() is None and self.sx is None:
                    self.error = str(e)   # Tor keeps connecting; the next request waits for it again
                    raise
                self.stop()
                self.stage, self.error = 'error', str(e)
                raise
            self.key, self.stage = key, 'ready'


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
        s = self.settings()
        if method == 'GET' and path == '/status':
            return 200, self.svc.status(s)
        if method == 'POST' and path == '/stop':
            self.quit.set()
            return 200, {'ok': True}
        self.last = time.time()
        if not s['enabled']:
            return 409, {'error': 'Private web search is off. Turn it on in Chat or Code settings.'}
        if method == 'POST' and path == '/search':
            q = ' '.join(str(body.get('q') or '').split())[:400]
            if not q:
                return 400, {'error': 'Nothing to search for.'}
            if not self.limits.ok('search', s['perMinute']):
                return 429, {'error': f'Too many searches: at most {s["perMinute"]} a minute (Private web search settings).'}
            n = body.get('n') if isinstance(body.get('n'), int) else 8
            t0 = time.time()
            try:
                self.svc.ensure(s, s['timeoutSec'] + 40)
                r = searx_search(q, max(1, min(n, 10)), s['timeoutSec'], self.searx_port)
            except ValueError as e:
                return 503, {'error': str(e), 'stage': self.svc.stage, 'tor': self.svc.tor_pct, 'starting': self.svc.stage == 'starting'}
            except OSError:
                return 503, {'error': "The private search engine didn't answer in time. Nothing else was tried.", 'stage': self.svc.stage}
            r.update({'route': s['route'], 'ms': int((time.time() - t0) * 1000)})
            if not r['results']:
                r['note'] = ('The search engines refused Tor this time. Try again for a new route through Tor, or pick other engines.'
                             if s['route'] == 'tor' and r['unresponsive'] else 'No results.')
            return 200, r
        if method == 'POST' and path == '/fetch':
            if not s['fetch']:
                return 409, {'error': 'Reading web pages is off in Private web search settings.'}
            url = str(body.get('url') or '').strip()
            why = url_problem(url)   # before anything starts (the direct route also checks the name's address later)
            if why:
                return 400, {'error': why}
            if not self.limits.ok('fetch', s['perMinute'] * 3):
                return 429, {'error': 'Too many pages at once. Try again in a minute.'}
            try:
                if s['route'] == 'tor':
                    self.svc.ensure(s, s['timeoutSec'] + 40)   # pages use Tor too: start it if a search hasn't
                t0 = time.time()
                r = fetch_page(url, s, body.get('max_chars') or 12000)
            except ValueError as e:
                if self.svc.stage == 'starting':
                    return 503, {'error': str(e), 'stage': 'starting', 'tor': self.svc.tor_pct, 'starting': True}
                return 400 if 'not opened' in str(e) or 'Only http' in str(e) or 'not a web address' in str(e) else 502, {'error': str(e)}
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
        print(f'route: {s["route"]}; starting (Tor can take up to a minute the first time)...', flush=True)
        svc.ensure(s, 120)
        r = searx_search('wikipedia', 5, 30)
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
            print('warning: no results. Some engines refuse Tor at times; try other engines in Private web search settings.', flush=True)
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
