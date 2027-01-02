"""Starts SearXNG (https://github.com/searxng/searxng, AGPL-3.0) unmodified, for Northstar's private web search.

search_helper.py runs this with the search venv's Python:
  python -I searxng_launch.py --src <Engine>\\search\\searxng-<commit> --settings <Engine>\\search\\settings.yml

SearXNG's own files are not changed. SearXNG is written for Linux: on Windows one of its modules imports `pwd`
(Linux user accounts) at load time, only to name the user in an error about its optional Valkey database, which
Northstar doesn't use. So on Windows this puts a small stand-in `pwd` module in place first. It then runs SearXNG's
own development server (Flask, threaded), which listens on the bind_address and port in settings.yml (127.0.0.1).
"""
import argparse
import logging
import os
import sys
import types


def stand_in_pwd():
    """A `pwd` module with the one call SearXNG makes (getpwuid(os.getuid()).pw_name), for Windows only."""
    m = types.ModuleType('pwd')

    class _Pw(tuple):
        pw_name = property(lambda self: self[0])

    m.getpwuid = lambda uid: _Pw((os.environ.get('USERNAME', 'user'), 'x', 0, 0, '', '', ''))
    sys.modules['pwd'] = m
    if not hasattr(os, 'getuid'):
        os.getuid = lambda: 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--src', required=True)
    ap.add_argument('--settings', required=True)
    a = ap.parse_args()
    src = os.path.abspath(a.src)
    if not os.path.isfile(os.path.join(src, 'searx', 'webapp.py')):
        print(f'error: no SearXNG in {src}', flush=True)
        sys.exit(1)
    os.environ['SEARXNG_SETTINGS_PATH'] = os.path.abspath(a.settings)
    for k in ('SEARXNG_DEBUG', 'SEARXNG_VALKEY_URL', 'SEARXNG_REDIS_URL', 'SEARXNG_PORT', 'SEARXNG_BIND_ADDRESS'):
        os.environ.pop(k, None)   # settings.yml decides; a stray variable must not open another port
    sys.path.insert(0, src)
    try:
        import pwd  # noqa: F401
    except ImportError:
        stand_in_pwd()
    from searx import webapp
    logging.disable(logging.CRITICAL)   # it started. From here on it would log refused searches, with the words in the address
    webapp.run()


if __name__ == '__main__':
    main()
