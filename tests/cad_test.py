"""Studio > Model: the CAD builder and job runner, with no GPU and no real Chat model (a fake one answers).

    <Northstar>\\cad\\.venv\\Scripts\\python.exe tests\\cad_test.py      (needs CadQuery: tools\\setup-cad.ps1)
    run.ps1 fast runs it when that Python exists.

Checks: a script builds into STEP, STL, 3MF, preview mesh, thumbnail and script; params change without the model;
the script check refuses files, network, other modules, raw OpenCascade and Python internals; a script that errors
goes back to the model and the fixed one builds; a build that never ends is stopped at the time limit; cancel stops
a job; a rebuild with new params needs no Chat model.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

TOOLS = Path(__file__).resolve().parent.parent / "desktop" / "tools"
sys.path.insert(0, str(TOOLS))
import cad_worker  # noqa: E402

FAILS: list[str] = []


def ok(cond: bool, what: str) -> None:
    print(("ok   " if cond else "FAIL ") + what)
    if not cond:
        FAILS.append(what)


PLATE = '''import cadquery as cq

params = {
    "length": 60,
    "width": 40,
    "thickness": 5,
    "hole_diameter": 5.5,
    "hole_spacing": 40,
}

result = (cq.Workplane("XY").box(params["length"], params["width"], params["thickness"])
          .faces(">Z").workplane()
          .pushPoints([(-params["hole_spacing"] / 2, 0), (params["hole_spacing"] / 2, 0)])
          .hole(params["hole_diameter"])
          .edges("|Z").fillet(3))
'''

BAD = {
    "import os": "import os\nresult = 1\n",
    "from subprocess": "from subprocess import run\nresult = 1\n",
    "open()": "import cadquery as cq\nopen('x.txt', 'w')\nresult = cq.Workplane().box(1, 1, 1)\n",
    "__import__": "result = __import__('os')\n",
    "getattr": "import cadquery as cq\nresult = getattr(cq, 'Workplane')\n",
    "dunder attribute": "import cadquery as cq\nresult = cq.Workplane.__init__.__globals__\n",
    "exporters": "import cadquery as cq\nr = cq.Workplane().box(1, 1, 1)\ncq.exporters.export(r, 'x.step')\nresult = r\n",
    "from cadquery import exporters": "from cadquery import exporters\nresult = 1\n",
    "raw OpenCascade": "import cadquery as cq\nresult = cq.Workplane().box(1, 1, 1).val().wrapped\n",
    "occ_impl": "import cadquery as cq\nresult = cq.occ_impl\n",
    "generator frame": "g = (x for x in [1])\nresult = g.gi_frame.f_back\n",
    "export method": "import cadquery as cq\nr = cq.Workplane().box(1, 1, 1)\nr.val().exportStep('x.step')\nresult = r\n",
    "class": "class A:\n    pass\nresult = A\n",
    "no result": "import cadquery as cq\npart = cq.Workplane().box(1, 1, 1)\n",
}


def test_worker(tmp: Path) -> None:
    out = tmp / "plate"
    r = cad_worker.build(PLATE, out)
    ok(r.get("ok") is True, f"a plate builds ({r.get('error', '')})")
    if not r.get("ok"):
        return
    ok(r["bbox"] == [60.0, 40.0, 5.0], f"the plate measures 60 x 40 x 5 mm (got {r['bbox']})")
    ok(r["params"]["hole_spacing"] == 40, "params are read from the script")
    step = (out / "model.step").read_text(errors="replace")
    ok(step.startswith("ISO-10303-21"), "STEP file is a STEP file")
    ok((out / "model.stl").stat().st_size > 1000, "STL written")
    ok("3mf" in r["files"] and zipfile.is_zipfile(out / "model.3mf"), "3MF written (a zip package)")
    mesh = json.loads((out / "model.mesh.json").read_text())
    ok(len(mesh["idx"]) % 3 == 0 and len(mesh["pos"]) % 3 == 0 and max(mesh["idx"]) < len(mesh["pos"]) // 3,
       "preview mesh is a valid triangle list")
    ok(len(mesh["edges"]) >= 12, f"preview has the CAD edges ({len(mesh['edges'])})")
    ok("svg" in r["files"] and (out / "model.svg").read_text().lstrip().startswith("<"), "thumbnail drawing written")
    ok((out / "model.py").read_text() == PLATE, "the script is saved as written")
    # params changed without the model: only known keys, same type
    out2 = tmp / "plate2"
    r2 = cad_worker.build(PLATE, out2, {"hole_spacing": 45, "length": "70", "evil": 1, "thickness": "x"})
    ok(r2.get("ok") and r2["bbox"][0] == 70.0 and r2["params"]["hole_spacing"] == 45, "params change the part")
    ok("evil" not in r2.get("params", {}) and r2.get("params", {}).get("thickness") == 5,
       "unknown or wrong-type params are ignored")
    ok('"hole_spacing": 45' in (out2 / "model.py").read_text(), "the saved script carries the new params")
    for name, src in BAD.items():
        rb = cad_worker.build(src, tmp / "bad")
        ok(rb.get("ok") is False and rb.get("kind") == "check", f"the check refuses: {name}")
    # Even with the check switched off (a setting), the script still only sees the restricted names.
    rb = cad_worker.build("import os\nresult = os\n", tmp / "bad2", check=False)
    ok(rb.get("ok") is False and "not allowed" in rb.get("error", ""), "with the check off, import os still fails")
    rb = cad_worker.build("import cadquery as cq\nresult = cq.Workplane().rect(5, 5)\n", tmp / "flat")
    ok(rb.get("ok") is False and rb.get("kind") == "invalid", "a part with no solid is refused with a reason")
    rb = cad_worker.build("import cadquery as cq\nresult = cq.Workplane().box(5, 5, 5).fillet(9)\n", tmp / "err")
    ok(rb.get("ok") is False and rb.get("kind") == "build" and "line 2" in rb.get("error", ""),
       f"a script error names its line ({rb.get('error', '')[:80]})")


class QuietServer(ThreadingHTTPServer):
    def handle_error(self, request, client_address):  # Cancel hangs up mid-answer on purpose; anything else still shows
        if not isinstance(sys.exc_info()[1], ConnectionError):
            super().handle_error(request, client_address)


class FakeLlm(BaseHTTPRequestHandler):
    answers: list[str] = []
    seen: list[dict] = []
    delay = 0.0

    def log_message(self, *a):  # quiet
        pass

    def do_POST(self):  # noqa: N802
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        FakeLlm.seen.append(body)
        text = FakeLlm.answers.pop(0) if FakeLlm.answers else "no more answers"
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        try:
            for i in range(0, len(text), 40):
                chunk = {"choices": [{"delta": {"content": text[i:i + 40]}}]}
                self.wfile.write(b"data: " + json.dumps(chunk).encode() + b"\n\n")
                self.wfile.flush()
                time.sleep(FakeLlm.delay)
            self.wfile.write(b"data: [DONE]\n\n")
        except (BrokenPipeError, ConnectionResetError):   # the job was cancelled mid-answer
            pass


def run_job(tmp: Path, name: str, env: dict, args: list[str], cancel_after: float | None = None) -> dict:
    status = tmp / f"{name}.json"
    e = dict(os.environ, **env)
    p = subprocess.Popen([sys.executable, "-I", "-u", str(TOOLS / "cad_run.py"), "--status", str(status),
                          "--job", str(tmp / name), *args], env=e)
    if cancel_after is not None:
        time.sleep(cancel_after)
        Path(str(status) + ".cancel").write_text("cancel")
    p.wait(300)
    return json.loads(status.read_text())


def test_runner(tmp: Path) -> None:
    srv = QuietServer(("127.0.0.1", 0), FakeLlm)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    llm = {"NORTHSTAR_CAD_LLM": f"http://127.0.0.1:{srv.server_address[1]}/v1"}
    try:
        # Try 1 has a mistake; its error goes back to the model and try 2 builds.
        FakeLlm.answers = ["Here it is:\n```python\n" + PLATE.replace('params["thickness"]', 'params["thick"]') + "```",
                           "<think>the key is thickness</think>\n```python\n" + PLATE + "```"]
        FakeLlm.seen = []
        s = run_job(tmp, "fix", llm | {"NORTHSTAR_CAD_PROMPT": "a mounting plate"}, ["--tries", "3"])
        ok(s["status"] == "done" and s["try"] == 2, f"a broken first script is fixed on try 2 ({s.get('error', '')})")
        ok(len(FakeLlm.seen) == 2 and "KeyError" in FakeLlm.seen[1]["messages"][-1]["content"],
           "the error goes back to the model")
        ok(FakeLlm.seen[0]["messages"][1]["content"] == "a mounting plate", "the prompt reaches the model")
        ok(s["result"]["files"]["step"] == "model.step" and Path(s["result"]["dir"], "model.step").exists(),
           "the finished files are in the job folder")
        # A change starts from the earlier script.
        FakeLlm.answers = ["```python\n" + PLATE.replace('"thickness": 5', '"thickness": 8') + "```"]
        FakeLlm.seen = []
        s = run_job(tmp, "change", llm | {"NORTHSTAR_CAD_PROMPT": "make it 8 mm thick",
                                          "NORTHSTAR_CAD_SCRIPT": str(Path(s["result"]["dir"], "model.py"))}, [])
        ok(s["status"] == "done" and s["result"]["bbox"][2] == 8.0, "a change builds from the earlier script")
        ok("Here is the current script" in FakeLlm.seen[0]["messages"][1]["content"], "a change shows the model the script")
        # Out of tries.
        FakeLlm.answers = ["```python\nimport os\nresult = 1\n```"] * 2
        s = run_job(tmp, "giveup", llm | {"NORTHSTAR_CAD_PROMPT": "x"}, ["--tries", "2"])
        ok(s["status"] == "failed" and "after 2 tries" in s["error"], "it stops after the set number of tries")
        # A build that never ends.
        FakeLlm.answers = ["```python\nimport cadquery as cq\nwhile True:\n    pass\nresult = 1\n```"]
        t0 = time.time()
        s = run_job(tmp, "loop", llm | {"NORTHSTAR_CAD_PROMPT": "x"}, ["--tries", "1", "--limit", "5"])
        ok(s["status"] == "failed" and "longer than 5 s" in s["error"] and time.time() - t0 < 40,
           "a build that never ends is stopped at the time limit")
        # Cancel while the model is writing.
        FakeLlm.answers = ["```python\n" + PLATE + "```" + " " * 4000]
        FakeLlm.delay = 0.05
        s = run_job(tmp, "cancel", llm | {"NORTHSTAR_CAD_PROMPT": "x"}, [], cancel_after=2.5)
        FakeLlm.delay = 0.0
        ok(s["status"] == "cancelled", f"cancel stops the job ({s['status']})")
        # Model not loaded.
        s = run_job(tmp, "nollm", {"NORTHSTAR_CAD_LLM": "http://127.0.0.1:9/v1", "NORTHSTAR_CAD_PROMPT": "x"}, [])
        ok(s["status"] == "failed" and "Chat model" in s["error"], "no Chat model gives a plain error")
        # Only a local address.
        s = run_job(tmp, "remote", {"NORTHSTAR_CAD_LLM": "http://example.com/v1", "NORTHSTAR_CAD_PROMPT": "x"}, [])
        ok(s["status"] == "failed" and "this computer" in s["error"], "the Chat model address must be local")
        # Rebuild with new params: no Chat model at all.
        src = tmp / "plate.py"
        src.write_text(PLATE)
        pj = tmp / "p.json"
        pj.write_text(json.dumps({"length": 90}))
        s = run_job(tmp, "rebuild", {"NORTHSTAR_CAD_LLM": "http://127.0.0.1:9/v1", "NORTHSTAR_CAD_SCRIPT": str(src),
                                     "NORTHSTAR_CAD_PARAMS": str(pj)}, [])
        ok(s["status"] == "done" and s["result"]["bbox"][0] == 90.0, "a params rebuild needs no Chat model")
        # Open a STEP file: the plate's own STEP, no Chat model; the original file is kept as the STEP download.
        step = tmp / "plate" / "model.step"
        s = run_job(tmp, "import", {"NORTHSTAR_CAD_LLM": "http://127.0.0.1:9/v1", "NORTHSTAR_CAD_IMPORT": str(step)}, [])
        res = s.get("result") or {}
        ok(s["status"] == "done" and res.get("bbox") == [60.0, 40.0, 5.0] and "py" not in res.get("files", {}) and res.get("solid") is True,
           f"a STEP file opens with its size and no script ({s.get('error', '')})")
        ok(s["status"] == "done" and Path(res["dir"], "model.step").read_bytes() == step.read_bytes(), "the opened STEP file is kept as it was")
        ok(s["status"] == "done" and Path(res["dir"], "model.mesh.json").exists() and Path(res["dir"], "model.stl").exists(), "an opened STEP gets a preview and an STL")
        bad = tmp / "bad.step"
        bad.write_text("ISO-10303-21; not really a part")
        s = run_job(tmp, "badimport", {"NORTHSTAR_CAD_IMPORT": str(bad)}, [])
        ok(s["status"] == "failed" and "STEP" in s["error"], f"a broken STEP file gives a plain error ({s.get('error', '')[:60]})")
    finally:
        srv.shutdown()


def main() -> int:
    tmp = Path(tempfile.mkdtemp(prefix="northstar-cad-"))
    try:
        test_worker(tmp)
        test_runner(tmp)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print(f"{len(FAILS)} check(s) failed" if FAILS else "all cad checks ok")
    return 1 if FAILS else 0


if __name__ == "__main__":
    sys.exit(main())
