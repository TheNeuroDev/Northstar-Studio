"""How well Private web search works on this computer: searches with made-up harmless words, through Tor and then directly.

  C:\\Northstar\\Engine\\search\\.venv\\Scripts\\python.exe tests\\search_measure.py [--root C:\\Northstar\\Engine] [--count 50]
                                                            [--only tor|direct] [--pause 6]

Needs the search installed (tools\\setup-search.ps1); without it: exit 3. It prints how long the start took, how many
searches worked, the median and the slowest time, and why the others failed (the words of tools\\search_helper.py).
It changes no settings and nothing of the installed search: it runs a SearXNG and a Tor of its own on free ports, with
their files in a temporary folder that it deletes. So Tor starts here as on the very first day, the slowest way.
"direct" sends the words from your own internet address. The pause keeps it within what a person would search: without
one the engines soon refuse. Both ways take about 10 minutes.
"""
import argparse
import collections
import os
import random
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desktop', 'tools'))
import search_helper as sh  # noqa: E402

FIRST = 'old small green wooden quiet round garden winter copper simple coastal northern paper silver mountain'.split()
THEN = 'kettle bridge lantern bicycle orchard clock harbor bread violin fence maple tractor compass blanket windmill'.split()
LAST = 'history repair colors recipe museum pattern facts care design weight names season sound map types'.split()


def installed(root):
    d = os.path.join(root, 'search')
    return (os.path.isfile(os.path.join(d, 'tor', 'tor', 'tor.exe')) and os.path.isdir(d)
            and any(n.startswith('searxng-') for n in os.listdir(d)))


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def measure(root, route, words, pause):
    """Starts the search for this route, sends each of the words once and prints what came of it. Returns
    {start, times: [seconds of each that worked], failed: Counter of reasons}, or None when it didn't start."""
    s = dict(sh.load_settings(root), enabled=True, route=route)
    work = tempfile.mkdtemp(prefix='northstar-search-')
    svc = sh.Services(root, searx_port=free_port(), tor_port=free_port(), work=work)
    times, failed = [], collections.Counter()
    print(f'\n{route}: starting ({", ".join(s["engines"])})', flush=True)
    try:
        t0, said = time.monotonic(), ''
        while True:
            try:
                svc.ensure(s, 1)
                break
            except sh.SearchError as e:
                if not e.starting:
                    print(f'{route}: did not start: {e} ({e.reason})', flush=True)
                    return None
                if str(e) != said:
                    said = str(e)
                    print(f'  {said}', flush=True)
        start = time.monotonic() - t0
        print(f'  ready after {start:.0f} s', flush=True)
        for i, q in enumerate(words):
            t = time.monotonic()
            try:
                r = sh.searx_search(q, 8, s['timeoutSec'] + 5, svc.searx_port, svc.sx_key)
                why = '' if r['results'] else sh.no_results(r['why'], len(s['engines']), route)[0]
            except sh.SearchError as e:
                why = e.reason
            took = time.monotonic() - t
            if why:
                failed[why] += 1
            else:
                times.append(took)
            print(f'  {i + 1:3} {took:5.1f} s  {why or "ok"}', flush=True)
            if i + 1 < len(words):
                time.sleep(max(0, pause - took))
        print(f'{route}: {len(times)} of {len(words)} worked'
              + (f', median {statistics.median(times):.1f} s, slowest {max(times):.1f} s' if times else '')
              + (', failed: ' + ', '.join(f'{k} {n}' for k, n in failed.most_common()) if failed else ''), flush=True)
        return {'start': start, 'times': times, 'failed': failed}
    finally:
        svc.stop()
        shutil.rmtree(work, ignore_errors=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--root', default='C:\\Northstar\\Engine')
    ap.add_argument('--count', type=int, default=50)
    ap.add_argument('--only', choices=['tor', 'direct'])
    ap.add_argument('--pause', type=float, default=6)
    a = ap.parse_args()
    py = os.path.join(a.root, 'search', '.venv', 'Scripts', 'python.exe')
    if not installed(a.root) or not os.path.isfile(py):
        print('Private web search is not installed here: run tools\\setup-search.ps1 first.')
        return 3
    if not os.path.samefile(sys.prefix, os.path.join(a.root, 'search', '.venv')):   # SearXNG needs its own Python
        return subprocess.call([py, '-I', os.path.abspath(__file__), *sys.argv[1:]])
    words = [' '.join(random.choice(x) for x in (FIRST, THEN, LAST)) for _ in range(max(1, a.count))]
    done = [measure(a.root, way, words, a.pause) for way in ([a.only] if a.only else ['tor', 'direct'])]
    return 0 if all(done) else 1


if __name__ == '__main__':
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        print('stopped')
        sys.exit(1)
