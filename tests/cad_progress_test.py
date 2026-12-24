"""3D Models > CAD code: what the progress line says, with no CadQuery and no real Chat model.

    python tests\\cad_progress_test.py      (any Python 3.8+; run.ps1 fast runs it)

A fake Chat model thinks, then writes; a stand-in builder fails once and then succeeds. Checks: each step is named
with its try ("Writing the script (try 1 of 2)", "Building (try 1 of 2)", "Fixing an error (try 2 of 2)") and the
seconds spent on it; thinking shows as such; building shows its own time limit; --no-think asks the model to skip
thinking and the default does not; the writing time limit stops a model that takes too long, with a message that
names that limit and not the building one.
"""

from __future__ import annotations

import json
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

TOOLS = Path(__file__).resolve().parent.parent / "desktop" / "tools"
sys.path.insert(0, str(TOOLS))
import cad_run  # noqa: E402

FAILS: list[str] = []


def ok(cond: bool, what: str) -> None:
    print(("ok   " if cond else "FAIL ") + what)
    if not cond:
        FAILS.append(what)


class QuietServer(ThreadingHTTPServer):
    def handle_error(self, request, client_address):  # the time limit hangs up mid-answer on purpose; anything else still shows
        if not isinstance(sys.exc_info()[1], ConnectionError):
            super().handle_error(request, client_address)


class FakeLlm(BaseHTTPRequestHandler):
    seen: list[dict] = []
    think_s = 2.2   # seconds of reasoning_content before the answer
    answer = "```python\n# a bracket with two holes, sized in mm, written slowly by the fake model\nresult = 1\n```"

    def log_message(self, *a):
        pass

    def do_POST(self):  # noqa: N802
        FakeLlm.seen.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        try:
            t0 = time.time()
            while time.time() - t0 < FakeLlm.think_s:
                self.wfile.write(b"data: " + json.dumps({"choices": [{"delta": {"reasoning_content": "hmm "}}]}).encode() + b"\n\n")
                self.wfile.flush()
                time.sleep(0.2)
            for i in range(0, len(FakeLlm.answer), 8):
                self.wfile.write(b"data: " + json.dumps({"choices": [{"delta": {"content": FakeLlm.answer[i:i + 8]}}]}).encode() + b"\n\n")
                self.wfile.flush()
                time.sleep(0.15)
            self.wfile.write(b"data: [DONE]\n\n")
        except ConnectionError:  # Windows also says ConnectionAbortedError
            pass


# Stands in for cad_worker.py: takes 1.5 s; the first try fails, the second writes a finished result.
STUB = r'''
import json, sys, time
from pathlib import Path
out = Path(sys.argv[-1])
time.sleep(1.5)
ok = out.name != "try-1"
(out / "result.json").write_text(json.dumps({"ok": ok, "kind": "build", "error": "" if ok else "NameError on line 2"}))
'''


def run(tmp: Path, name: str, argv: list[str]) -> tuple[dict, list[str]]:
    msgs: list[str] = []
    orig = cad_run.Job.write

    def write(self, **kv):
        orig(self, **kv)
        if not msgs or msgs[-1] != self.s["message"]:
            msgs.append(self.s["message"])
    cad_run.Job.write = write
    try:
        sys.argv = ["cad_run.py", "--status", str(tmp / f"{name}.json"), "--job", str(tmp / name), *argv]
        cad_run.main()
    finally:
        cad_run.Job.write = orig
    return json.loads((tmp / f"{name}.json").read_text()), msgs


def main() -> int:
    tmp = Path(tempfile.mkdtemp())
    stub = tmp / "stub_worker.py"
    stub.write_text(STUB)
    cad_run.WORKER = stub
    srv = QuietServer(("127.0.0.1", 0), FakeLlm)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    import os
    os.environ["NORTHSTAR_CAD_LLM"] = f"http://127.0.0.1:{srv.server_address[1]}/v1"
    os.environ["NORTHSTAR_CAD_PROMPT"] = "a bracket"

    s, msgs = run(tmp, "steps", ["--tries", "2", "--limit", "60"])
    print("   messages:", msgs)
    ok(s["status"] == "done" and s["try"] == 2, f"try 1 fails, try 2 builds ({s.get('error', '')})")
    ok(any(m.startswith("Writing the script (try 1 of 2) · thinking it through · ") for m in msgs), "thinking shows with its try and seconds")
    ok(any(m.startswith("Writing the script (try 1 of 2) · ") and " characters · " in m for m in msgs), "writing shows characters and seconds")
    ok(any(m.startswith("Building (try 1 of 2) · ") and m.endswith(" s of 60 s") for m in msgs), "building shows its seconds and the building limit")
    ok(any(m.startswith("Building (try 1 of 2) · 1 s of 60 s") for m in msgs), "the building seconds count up while it runs")
    ok(any(m.startswith("Fixing an error (try 2 of 2) · ") for m in msgs), "a fix is named as one, with its try")
    ok(any(m.startswith("Building (try 2 of 2) · ") for m in msgs), "the second build names its try")
    secs = [int(m.split(" · ")[-1].split(" ")[0]) for m in msgs if m.startswith("Writing the script (try 1 of 2) · thinking")]
    ok(len(secs) >= 2 and secs == sorted(secs) and secs[-1] >= 1, f"the writing seconds count up ({secs})")
    ok("chat_template_kwargs" not in FakeLlm.seen[0], "thinking is left on by default")

    FakeLlm.seen = []
    FakeLlm.think_s = 0
    s, _ = run(tmp, "nothink", ["--tries", "2", "--no-think"])
    ok(FakeLlm.seen and FakeLlm.seen[0].get("chat_template_kwargs") == {"enable_thinking": False}, "--no-think asks the model to skip thinking")

    FakeLlm.think_s = 40
    t0 = time.time()
    s, _ = run(tmp, "slow", ["--tries", "1", "--llm-timeout", "30"])
    ok(s["status"] == "failed" and "longer than 30 s, the time limit for writing" in s["error"] and time.time() - t0 < 38,
       f"the writing time limit stops a slow model and says which limit ({s.get('error', '')[:90]})")
    srv.shutdown()
    print("\nall passed" if not FAILS else f"\n{len(FAILS)} failed")
    return 1 if FAILS else 0


if __name__ == "__main__":
    sys.exit(main())
