"""laptop/voice_bridge.py: settings, where the key may go, what a dry run gets, and stopping on a locked screen.
  python tests\\voice_bridge_test.py      no Northstar, no Freefall, nothing is clicked or typed
"""
import contextlib, http.server, io, json, os, sys, tempfile, threading, tomllib

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "laptop"))
import voice_bridge as b

fails = 0


def check(name, ok):
    global fails
    print(("  ok   " if ok else "  FAIL ") + name)
    fails += not ok


def raises(f, *a):
    try:
        f(*a)
        return False
    except (OSError, ValueError):
        return True


tmp = tempfile.mkdtemp()
# ---- settings ----
p = os.path.join(tmp, "c.json")
check("no settings file is an empty one", b.load_config(p) == {})
open(p, "w").write("{broken")
check("a broken settings file is an error, never overwritten", raises(b.load_config, p))
b.save_config({"keep": 1, "voiceControl": {"key": "k"}}, p)
check("saved and read back", b.load_config(p)["keep"] == 1)
# ---- where the key may go ----
url = lambda u: b.base_url({"publicUrl": u})
check("https, or this computer", url("https://desk.example.test/") == "https://desk.example.test" and url("http://127.0.0.1:1240") == "http://127.0.0.1:1240")
check("not plain http to another computer", raises(url, "http://desk.example.test") and raises(url, "http://127.0.0.1.example.test"))
check("not the placeholder, nothing, or a login in the address", raises(url, "https://YOUR-pc.example") and raises(url, "") and raises(url, "https://a:b@desk.example.test"))

seen = []


class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        seen.append((self.path, self.headers.get("Authorization")))
        if "models" in self.path:
            self.send_response(302); self.send_header("Location", "/elsewhere"); self.end_headers()
        else:
            self.send_response(401); self.end_headers(); self.wfile.write(b'{"error":"That key is not valid here."}')

    def log_message(self, *a):
        pass


srv = http.server.HTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
cfg = {"publicUrl": f"http://127.0.0.1:{srv.server_port}", "voiceControl": {"key": "vc_secret", "maxTokens": 2000}}
check("a redirect is not followed, so the key stays put", raises(b.call, cfg, "/v1/models") and [s[0] for s in seen] == ["/gw/voice-control/v1/models"] and seen[0][1] == "Bearer vc_secret")
try:
    b.call(cfg, "/x"); msg = ""
except OSError as e:
    msg = b.why(e)
check("a refusal is shown in Northstar's words, without the key", msg == "That key is not valid here.")
srv.shutdown()
check("an unreachable desktop is said plainly", raises(b.call, {"publicUrl": "http://127.0.0.1:9"}, "/x"))

# ---- a dry run ----
ff = os.path.join(tmp, "Freefall")
os.makedirs(os.path.join(ff, "brain", "python", "Lib", "site-packages", "freefall-9.8.7.dist-info"))
open(os.path.join(ff, "brain", "python", "python.exe"), "w").close()
cfg["voiceControl"]["freefallDir"] = ff
check("Freefall and its version are found", b.find_freefall(cfg) == ff and b.freefall_version(ff) == "9.8.7")
os.environ.update(OPENAI_API_KEY="cloud", FREEFALL_PROVIDER="openai:gpt", freefall_dry_run="false")


class Run:
    """Stands in for Freefall: remembers how it was started, ends after `polls` checks."""
    made = []

    def __init__(self, args, cwd, env):
        self.args, self.cwd, self.env, self.polls, self.killed, self.returncode = args, cwd, env, 2, False, None
        with open(args[args.index("--config") + 1], "rb") as f:
            self.conf = tomllib.load(f)
        Run.made.append(self)

    def poll(self):
        self.polls -= 1
        if self.killed or self.polls < 0:
            self.returncode = 0
        return self.returncode

    def kill(self):
        self.killed = True

    def wait(self):
        return 0


def go(text, locks):
    it = iter(locks)
    with contextlib.redirect_stdout(io.StringIO()) as out:
        code = b.dry_run(cfg, text, locked=lambda: next(it, locks[-1]), start=Run, poll=0)
    return code, out.getvalue()


code, _ = go("--live open Notepad", [False])
r = Run.made[-1]
check("it runs to the end", code == 0 and not r.killed)
check("always a dry run, and the task can't become an option", "--dry-run" in r.args and r.args[-1] == "--text=--live open Notepad" and r.conf["dry_run"] is True)
check("only the desktop's model, through Voice Control's route", r.conf["provider"] == "openai-compatible:northstar-chat" and r.conf["grounder"] == "" and r.conf["decider"] == "local"
      and r.conf["base_urls"]["openai-compatible"] == cfg["publicUrl"] + "/gw/voice-control/v1" and r.conf["max_tokens"] == 2000)
check("cloud keys and Freefall's own overrides are not passed on", "OPENAI_API_KEY" not in r.env and not [k for k in r.env if k.upper().startswith("FREEFALL_")] and r.env["OPENAI_COMPATIBLE_API_KEY"] == "vc_secret")
check("the key is not on the command line or in the file", "vc_secret" not in json.dumps([r.args, r.conf]))
go("second", [False])
check("each run gets its own empty to-do list, deleted after", Run.made[-1].conf["data_dir"] != r.conf["data_dir"] and not os.path.exists(r.cwd) and not os.path.exists(Run.made[-1].cwd))
n = len(Run.made)
code, out = go("x", [True])
check("locked: nothing starts", code == 2 and len(Run.made) == n and "locked" in out)
code, out = go("x", [False, True])
check("locked during a run: it is stopped", code == 2 and Run.made[-1].killed and "stopped" in out and not os.path.exists(Run.made[-1].cwd))

# ---- the lock check ----
real = b.session_flags, b.input_desktop
for flags, desk, want in ((1, "Default", False), (0, "Default", True), (None, "Default", True), (1, "Winlogon", True), (1, "", True)):
    b.session_flags, b.input_desktop = (lambda f=flags: f), (lambda d=desk: d)
    check(f"Windows says {flags}, desktop '{desk}': {'locked' if want else 'in use'}", b.screen_locked() is want)
b.session_flags, b.input_desktop = real
check("the real check answers", isinstance(b.screen_locked(), bool))

import shutil
shutil.rmtree(tmp, ignore_errors=True)
print(f"voice_bridge_test: {fails} failed" if fails else "voice_bridge_test: all passed")
sys.exit(1 if fails else 0)
