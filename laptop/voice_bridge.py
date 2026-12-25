"""Voice Control's bridge: runs on the computer Freefall controls and calls out to Northstar (docs/VOICE-CONTROL.md).

  python laptop\\voice_bridge.py setup             asks for the key from Code > Voice Control and saves it
  python laptop\\voice_bridge.py                   tells Northstar this computer is here (the launcher starts this)
  python laptop\\voice_bridge.py check             says what works and what doesn't
  python laptop\\voice_bridge.py dry-run "task"    shows Freefall's plan for a task; it never clicks or types

Settings: northstar.config.json next to the launcher (gitignored). Opens no port. Standard library only, Windows only.
"""

import ctypes
import getpass
import glob
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from ctypes import wintypes
from urllib.parse import urlsplit

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONFIG = os.path.join(REPO, "northstar.config.json")
LOG = os.path.join(REPO, "app", "voice-bridge.log")
EVERY = 5  # seconds between hellos (the gateway calls a computer offline after 20)
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


# ---------------- settings ----------------
def load_config(path=CONFIG):
    """A missing file is an empty config; one that can't be read raises, so setup never overwrites it."""
    if not os.path.exists(path):
        return {}
    with open(path, encoding="utf-8-sig") as f:
        d = json.load(f)
    if not isinstance(d, dict):
        raise ValueError("it is not a JSON object")
    return d


def save_config(cfg, path=CONFIG):
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(cfg, f, indent=2, ensure_ascii=False)
    os.replace(path + ".tmp", path)


def voice(cfg):
    v = cfg.get("voiceControl")
    return v if isinstance(v, dict) else {}


def base_url(cfg):
    """Northstar's address. The key and screenshots go there, so plain http is only for this same computer."""
    url = str(cfg.get("publicUrl") or "").rstrip("/")
    p = urlsplit(url)
    if "YOUR-" in url or not p.hostname or p.username or p.path or p.query:
        raise ValueError("publicUrl in northstar.config.json is not set")
    if p.scheme != "https" and not (p.scheme == "http" and p.hostname in ("127.0.0.1", "localhost")):
        raise ValueError("publicUrl must start with https:// (http:// only for 127.0.0.1)")
    return url


def find_freefall(cfg):
    """The folder with brain\\python\\python.exe, or None."""
    home = os.path.expanduser("~")
    tries = [voice(cfg).get("freefallDir"), os.path.join(home, "Freefall"), os.path.join(home, "Freefall", "PFiles64", "Freefall"),
             os.path.join(os.environ.get("ProgramFiles", r"C:\Program Files"), "Freefall")]
    for d in tries:
        if d and os.path.isfile(freefall_python(str(d))):
            return str(d)
    return None


def freefall_python(folder):
    return os.path.join(folder, "brain", "python", "python.exe")


def freefall_version(folder):
    found = glob.glob(os.path.join(glob.escape(folder), "brain", "python", "Lib", "site-packages", "freefall-*.dist-info"))
    return os.path.basename(found[0])[len("freefall-"):-len(".dist-info")] if found else ""


# ---------------- is this computer locked? ----------------
class _SessionInfo(ctypes.Structure):  # the start of WTSINFOEXW; its data is 8-byte aligned
    _fields_ = [("level", wintypes.DWORD), ("pad", wintypes.DWORD), ("session", wintypes.ULONG),
                ("state", ctypes.c_int), ("flags", wintypes.LONG)]


def session_flags():
    """Windows' own lock flag for this session: 0 locked, 1 unlocked, None unknown."""
    wts = ctypes.WinDLL("wtsapi32")
    wts.WTSQuerySessionInformationW.argtypes = [wintypes.HANDLE, wintypes.DWORD, ctypes.c_int,
                                                ctypes.POINTER(ctypes.c_void_p), ctypes.POINTER(wintypes.DWORD)]
    wts.WTSFreeMemory.argtypes = [ctypes.c_void_p]
    buf, size = ctypes.c_void_p(), wintypes.DWORD()
    if not wts.WTSQuerySessionInformationW(None, 0xFFFFFFFF, 25, ctypes.byref(buf), ctypes.byref(size)):  # WTSSessionInfoEx
        return None
    try:
        if size.value < ctypes.sizeof(_SessionInfo):
            return None
        info = _SessionInfo.from_address(buf.value)
        return info.flags if info.level == 1 else None
    finally:
        wts.WTSFreeMemory(buf)


def input_desktop():
    """The desktop that gets the keyboard: "Default" normally, "Winlogon" for sign-in and admin prompts ("" = no access)."""
    u = ctypes.WinDLL("user32")
    u.OpenInputDesktop.restype = wintypes.HANDLE
    u.GetUserObjectInformationW.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD, ctypes.c_void_p]
    u.CloseDesktop.argtypes = [wintypes.HANDLE]
    h = u.OpenInputDesktop(0, False, 1)
    if not h:
        return ""
    try:
        name = ctypes.create_unicode_buffer(64)
        return name.value if u.GetUserObjectInformationW(h, 2, name, ctypes.sizeof(name), None) else ""
    finally:
        u.CloseDesktop(h)


def screen_locked():
    """Both must say "in use", and anything unknown counts as locked. The desktop name alone is not enough: Windows 11
    can show its PIN page on the normal desktop, where a screenshot works and a plan once typed a guessed PIN."""
    try:
        return session_flags() != 1 or input_desktop().lower() != "default"
    except OSError:
        return True


# ---------------- talking to Northstar ----------------
class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):  # the key goes to publicUrl only
        return None


_open = urllib.request.build_opener(urllib.request.ProxyHandler({}), _NoRedirect).open


def call(cfg, path, body=None, timeout=15):
    r = urllib.request.Request(base_url(cfg) + "/gw/voice-control" + path,
                               data=None if body is None else json.dumps(body).encode(),
                               headers={"Authorization": "Bearer " + str(voice(cfg).get("key") or ""), "Content-Type": "application/json"})
    with _open(r, timeout=timeout) as a:
        return json.load(a)


def why(e):
    """One plain sentence for a failed call; never holds the key."""
    if isinstance(e, urllib.error.HTTPError):
        try:
            return str(json.load(e)["error"])
        except (ValueError, KeyError, TypeError, OSError):
            return f"Northstar answered HTTP {e.code}"
    if isinstance(e, (urllib.error.URLError, TimeoutError)):
        return "Northstar can't be reached"
    return str(e)


def hello(cfg):
    folder = find_freefall(cfg)
    call(cfg, "/hello", {"name": socket.gethostname()[:40], "freefall": bool(folder),
                         "version": freefall_version(folder) if folder else "", "locked": screen_locked()})


# ---------------- a dry run ----------------
def run_files(cfg, tmp):
    """Freefall's settings for one run, in a folder made for it. The to-do list Freefall keeps between runs starts empty, so
    an old task can't slip into this one, and your own Freefall settings are not read, so it can't pick a cloud model."""
    p = os.path.join(tmp, "freefall.toml")
    limit = voice(cfg).get("maxTokens")
    # A thinking model spends reply tokens on thinking first; Freefall's own 600 can cut a plan short.
    limit = limit if type(limit) is int and 100 <= limit <= 32000 else 1500
    q = json.dumps  # a JSON string is a valid TOML string
    with open(p, "w", encoding="utf-8") as f:
        f.write('provider = "openai-compatible:northstar-chat"\ndecider = "local"\nstt = "whisper-local"\ngrounder = ""\n'
                f"dry_run = true\nmax_tokens = {limit}\nmax_seconds = 300.0\ndata_dir = {q(os.path.join(tmp, 'data'))}\n"
                f"runs_dir = {q(os.path.join(tmp, 'runs'))}\n[base_urls]\nopenai-compatible = {q(base_url(cfg) + '/gw/voice-control/v1')}\n")
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("FREEFALL_") and not k.upper().endswith("_API_KEY")}
    env["OPENAI_COMPATIBLE_API_KEY"] = str(voice(cfg).get("key") or "")
    env["PYTHONIOENCODING"] = "utf-8"
    return p, env


def dry_run(cfg, text, locked=screen_locked, start=subprocess.Popen, poll=0.5):
    """0 = finished; 2 = refused or stopped because the computer is locked; otherwise Freefall's own exit code."""
    folder = find_freefall(cfg)
    if not folder:
        print("Freefall was not found. Set voiceControl.freefallDir in northstar.config.json.")
        return 1
    if locked():
        print("This computer is locked, so nothing was started.")
        return 2
    tmp = tempfile.mkdtemp(prefix="northstar-freefall-")
    p = None
    try:
        conf, env = run_files(cfg, tmp)
        p = start([freefall_python(folder), "-B", "-m", "freefall.cli", "run", "--config", conf, "--dry-run", "--text=" + text], cwd=tmp, env=env)
        while p.poll() is None:
            if locked():
                print("This computer was locked, so the run was stopped.")
                return 2
            time.sleep(poll)
        return p.returncode
    finally:
        if p and p.poll() is None:
            p.kill()
            p.wait()
        shutil.rmtree(tmp, ignore_errors=True)


# ---------------- commands ----------------
def log(msg):
    if sys.stdout:
        print(msg, flush=True)
    try:
        os.makedirs(os.path.dirname(LOG), exist_ok=True)
        with open(LOG, "a", encoding="utf-8") as f:
            f.write(time.strftime("%Y-%m-%d %H:%M:%S ") + msg + "\n")
    except OSError:
        pass


def serve(parent):
    k = ctypes.WinDLL("kernel32")
    k.OpenProcess.restype = wintypes.HANDLE
    k.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    h = k.OpenProcess(0x00100000, False, parent) if parent else None  # SYNCHRONIZE
    if parent and not h:
        return 1  # the launcher is already gone
    said = None
    while True:
        try:
            hello(load_config())  # read each time, so a new key works without a restart
            now = "connected"
        except (OSError, ValueError) as e:
            now = why(e)
        if now != said:
            log(now)
            said = now
        if h:
            if k.WaitForSingleObject(h, EVERY * 1000) == 0:
                return 0
        else:
            time.sleep(EVERY)


def setup():
    cfg = load_config()
    try:
        base_url(cfg)
    except ValueError:
        cfg["publicUrl"] = input("Northstar's address (https://..., or http://127.0.0.1:1240 on the PC that runs it): ").strip().rstrip("/")
        base_url(cfg)
    v = dict(voice(cfg))
    v["key"] = getpass.getpass("Paste the key from Code > Voice Control (it stays hidden): ").strip()
    cfg["voiceControl"] = v
    if not find_freefall(cfg):
        v["freefallDir"] = input("Freefall's folder (the one with 'brain' in it): ").strip().strip('"')
    try:
        hello(cfg)
    except (OSError, ValueError) as e:
        print("Not saved: " + why(e))
        return 1
    save_config(cfg)
    print("Connected and saved. Northstar's launcher starts the bridge from now on.")
    return 0


def check():
    cfg = load_config()
    folder = find_freefall(cfg)
    print("Freefall:  " + (f"{freefall_version(folder)} in {folder}" if folder else "not found"))
    print("Screen:    " + ("locked" if screen_locked() else "unlocked"))
    ok = bool(folder)
    for what, path, body in (("Northstar:", None, None), ("Model:    ", "/v1/models", None)):
        try:
            hello(cfg) if path is None else call(cfg, path)
            print(what + " connected")
        except (OSError, ValueError) as e:
            ok = False
            print(what + " " + why(e))
    return 0 if ok else 1


def main(a):
    if a == ["setup"]:
        return setup()
    if a == ["check"]:
        return check()
    if len(a) == 2 and a[0] == "dry-run" and a[1].strip():
        return dry_run(load_config(), a[1])
    if not a or (len(a) == 2 and a[0] == "--parent" and a[1].isdigit()):
        return serve(int(a[1]) if a else 0)
    print(__doc__)
    return 1


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except KeyboardInterrupt:
        sys.exit(130)
    except (OSError, ValueError) as err:
        log("error: " + why(err))
        sys.exit(1)
