"""Run one Studio > 3D Models job: the local Chat model writes a CadQuery script, cad_worker.py builds it.

Started by the gateway (gw\\cad.ps1) with the 3D Models engine's own Python (<Northstar>\\cad\\.venv, made by
tools\\setup-cad.ps1):

    python -I -u cad_run.py --status <status.json> --job <job folder> [--tries 3] [--limit 60] [--no-check]

Input travels in environment variables, never on the command line:
    NORTHSTAR_CAD_PROMPT   what to make, or what to change (empty: rebuild NORTHSTAR_CAD_SCRIPT as it is)
    NORTHSTAR_CAD_SCRIPT   path of an earlier model.py to change or rebuild (optional)
    NORTHSTAR_CAD_PARAMS   path of a JSON file of params to set before building (optional)
    NORTHSTAR_CAD_IMPORT   path of a STEP file to open instead (no Chat model): preview and STL, 3MF, GLB copies
    NORTHSTAR_CAD_LLM      the Chat model's OpenAI-style address (default http://127.0.0.1:8099/v1)
    NORTHSTAR_CAD_KEY      the key for it, when Northstar's front door runs the engines
    NORTHSTAR_CAD_MODEL    the model alias to ask (default northstar-chat)

Progress goes to the status file the gateway polls:
    {"status": "running|done|failed|cancelled", "stage": "write|build|done", "message": "...", "progress": 0.4,
     "try": 1, "tries": 3, "error": "...", "result": {...cad_worker result...}}
Cancel: create <status file>.cancel; the job stops at its next check (a running build is ended).

Each try is one cad_worker.py process in <job>\\try-N, ended after --limit seconds. When a try fails, its error goes
back to the Chat model, which fixes the script (up to --tries tries in all). The finished files are in the last
try's folder, named in result.files; the gateway copies them into Studio's archive.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
# The builder gets a short environment: what Windows and Python need to start, and no proxy or key variables.
KEEP_ENV = {"SYSTEMROOT", "SYSTEMDRIVE", "WINDIR", "PATH", "TEMP", "TMP", "HOME", "USERPROFILE", "LOCALAPPDATA",
            "APPDATA", "PROGRAMDATA", "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "OS", "LANG"}
WORKER = HERE / "cad_worker.py"

SYSTEM = """You write CadQuery (Python) scripts that build one mechanical part.

Rules:
- Start with: import cadquery as cq
- Then one dict named params with every dimension in millimetres, with plain snake_case names, for example
  params = {"length": 80, "width": 40, "thickness": 5, "hole_diameter": 6.5}
  Use params["name"] everywhere below; never repeat a number that is in params.
- Build the part with cq.Workplane (box, cylinder, rect, circle, polygon, extrude, revolve, cutBlind, hole,
  cboreHole, cskHole, fillet, chamfer, shell, union, cut, intersect, mirror, pushPoints, rarray, polarArray).
- Put the finished solid in a variable named result.
- Only import cadquery and math. No files, printing, exporting, show_object or other libraries.
- Z is up. Center the part on the origin unless asked otherwise. Keep fillets smaller than the edges they round.
- Real-world sizes: metric screw clearance holes (M3 3.4 mm, M4 4.5 mm, M5 5.5 mm, M6 6.6 mm) unless told.

Answer with the whole script in one ```python block and nothing else."""

FIX = """That script failed:
{error}

Fix it. Keep the same params names where you can, and keep what already worked. Answer with the whole script
in one ```python block and nothing else."""

CHANGE = """Here is the current script for this part:
```python
{script}
```
Change it: {prompt}

Keep the params names that still apply. Answer with the whole script in one ```python block and nothing else."""


class Cancelled(Exception):
    pass


class Job:
    def __init__(self, status: Path, tries: int):
        self.status_path, self.cancel_path = status, Path(str(status) + ".cancel")
        self.s = {"status": "running", "stage": "write", "message": "Starting", "progress": 0.02,
                  "try": 0, "tries": tries, "error": "", "result": None}

    def write(self, **kv) -> None:
        self.s.update(kv)
        tmp = Path(str(self.status_path) + ".tmp")
        tmp.write_text(json.dumps(self.s), encoding="utf-8")
        # Windows refuses the swap while the gateway has the file open for a read: retry for up to 2 s.
        for attempt in range(40):
            try:
                os.replace(tmp, self.status_path)
                return
            except PermissionError:
                if attempt == 39:
                    raise
                time.sleep(0.05)

    def check_cancel(self) -> None:
        if self.cancel_path.exists():
            raise Cancelled()


def extract_code(text: str) -> str:
    """The script from a chat answer: the longest ```python (or bare ```) block, else the answer itself."""
    text = re.sub(r"<think>.*?</think>", "", text, flags=re.S)
    blocks = re.findall(r"```(?:python|py)?[ \t]*\n(.*?)```", text, flags=re.S)
    if blocks:
        return max(blocks, key=len).strip() + "\n"
    return text.strip() + "\n"


def ask_llm(messages: list[dict], job: Job, timeout: float, label: str = "Writing the script", think: bool = True) -> str:
    """One chat completion from the local llama-server (OpenAI-style, no key, nothing leaves the PC).
    Streams, so a cancel is seen between tokens rather than after the whole answer. label names the step in the
    progress line, with the seconds spent on it. think False asks the model to skip its thinking phase
    (chat_template_kwargs, as Chat does; models without a thinking switch ignore it): a reasoning model can
    otherwise think for several minutes before it writes the first line of the script."""
    base = os.environ.get("NORTHSTAR_CAD_LLM", "http://127.0.0.1:8099/v1").rstrip("/")
    key = os.environ.get("NORTHSTAR_CAD_KEY", "")
    if not re.match(r"^http://(127\.0\.0\.1|localhost)(:\d+)?(/|$)", base):
        raise RuntimeError("the Chat model address must be on this computer (127.0.0.1)")
    body = {"model": os.environ.get("NORTHSTAR_CAD_MODEL", "northstar-chat"), "messages": messages,
            "temperature": 0.2, "max_tokens": 6000, "stream": True}
    if not think:
        body["chat_template_kwargs"] = {"enable_thinking": False}
    req = urllib.request.Request(base + "/chat/completions", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json", **({"Authorization": f"Bearer {key}"} if key else {})})
    out, start, last, thought = [], time.time(), 0.0, False
    job.write(message=f"{label} · waiting for the Chat model")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:   # noqa: S310 - local address checked above
            for raw in r:
                line = raw.decode("utf-8", "replace").strip()
                if not line.startswith("data:"):
                    continue
                data = line[5:].strip()
                if data == "[DONE]":
                    break
                try:
                    delta = json.loads(data)["choices"][0].get("delta") or {}
                except (ValueError, KeyError, IndexError):
                    continue
                out.append(delta.get("content") or "")
                thought = thought or bool(delta.get("reasoning_content"))
                now = time.time()
                if now - last > 1.0:
                    last = now
                    job.check_cancel()
                    n = sum(len(x) for x in out)
                    el = int(now - start)
                    job.write(message=f"{label} · {n} characters · {el} s" if n else
                              f"{label} · {'thinking it through' if thought else 'waiting for the Chat model'} · {el} s")
                if now - start > timeout:
                    raise RuntimeError(f"writing the script took longer than {int(timeout)} s, the time limit for "
                                       "writing. Turn thinking off or allow more time in Settings, or ask for a simpler part")
    except urllib.error.URLError as e:
        raise RuntimeError(f"could not reach the Chat model ({e.reason}). Is it loaded?") from None
    text = "".join(out)
    if not text.strip():
        raise RuntimeError("the Chat model gave an empty answer")
    return text


def build(script: Path, out: Path, params: Path | None, limit: float, check: bool, job: Job, imp: bool = False,
          label: str = "") -> dict:
    """One cad_worker.py process, ended after limit seconds or on cancel. imp: script is a STEP file to open.
    label: the progress line's step name; the seconds spent and the limit are added to it each second."""
    args = [sys.executable, "-I", "-u", str(WORKER)] + (["--import"] if imp else []) + [str(script), str(out)]
    if params and not imp:
        args += ["--params", str(params)]
    if not check and not imp:
        args.append("--no-check")
    env = {k: v for k, v in os.environ.items() if k.upper() in KEEP_ENV}
    env["PYTHONIOENCODING"] = "utf-8"
    p = subprocess.Popen(args, cwd=str(out), env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                         creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    start = last = time.time()
    if label:
        job.write(message=f"{label} · 0 s of {int(limit)} s")
    try:
        while p.poll() is None:
            time.sleep(0.25)
            if job.cancel_path.exists():
                raise Cancelled()
            if label and time.time() - last >= 1.0:
                last = time.time()
                job.write(message=f"{label} · {int(last - start)} s of {int(limit)} s")
            if time.time() - start > limit:
                p.kill()
                p.wait(10)
                return {"ok": False, "kind": "build", "error": f"building took longer than {int(limit)} s, the time limit for "
                        "building (a loop that never ends, or far too much detail); make it simpler"}
    finally:
        if p.poll() is None:
            p.kill()
            p.wait(10)
    res = out / "result.json"
    if res.exists():
        return json.loads(res.read_text(encoding="utf-8"))
    err = (p.stderr.read() if p.stderr else b"").decode("utf-8", "replace").strip().splitlines()[-3:]
    return {"ok": False, "kind": "build", "error": "the builder stopped: " + " ".join(err)[:800]}


def run(a: argparse.Namespace) -> int:
    job = Job(Path(a.status), a.tries)
    root = Path(a.job)
    root.mkdir(parents=True, exist_ok=True)
    prompt = os.environ.get("NORTHSTAR_CAD_PROMPT", "").strip()
    base_script = os.environ.get("NORTHSTAR_CAD_SCRIPT", "")
    params_file = os.environ.get("NORTHSTAR_CAD_PARAMS", "")
    old = Path(base_script).read_text(encoding="utf-8") if base_script else ""
    imp = os.environ.get("NORTHSTAR_CAD_IMPORT", "")
    try:
        job.write()
        if imp:   # a STEP file the user opened: no Chat model, no script
            out = root / "try-1"
            out.mkdir(exist_ok=True)
            job.write(stage="build", message="Reading the STEP file", progress=0.5, **{"try": 1})
            r = build(Path(imp), out, None, a.limit, True, job, imp=True)
            if not r.get("ok"):
                raise RuntimeError(r.get("error") or "the STEP file could not be opened")
            job.write(status="done", stage="done", message="3D model ready", progress=1.0, result=r | {"dir": str(out)})
            return 0
        if not prompt:   # rebuild an earlier script, with new params: no Chat model needed
            if not old:
                raise RuntimeError("nothing to build: no prompt and no earlier script")
            out = root / "try-1"
            out.mkdir(exist_ok=True)
            (out / "input.py").write_text(old, encoding="utf-8")
            job.write(stage="build", message="Building", progress=0.5, **{"try": 1})
            r = build(out / "input.py", out, Path(params_file) if params_file else None, a.limit, a.check, job, label="Building")
            if not r.get("ok"):
                raise RuntimeError(r.get("error") or "the build failed")
            job.write(status="done", stage="done", message="3D model ready", progress=1.0, result=r | {"dir": str(out)})
            return 0
        msgs = [{"role": "system", "content": SYSTEM},
                {"role": "user", "content": CHANGE.format(script=old.strip(), prompt=prompt) if old else prompt}]
        last_err = ""
        for n in range(1, a.tries + 1):
            job.check_cancel()
            frac = (n - 1) / a.tries
            of = f"(try {n} of {a.tries})"
            write_label = f"Writing the script {of}" if n == 1 else f"Fixing an error {of}"
            job.write(stage="write", message=write_label, progress=0.05 + 0.9 * frac, **{"try": n})
            answer = ask_llm(msgs, job, a.llm_timeout, write_label, a.think)
            code = extract_code(answer)
            out = root / f"try-{n}"
            out.mkdir(exist_ok=True)
            (out / "input.py").write_text(code, encoding="utf-8")
            job.write(stage="build", message=f"Building {of}", progress=0.05 + 0.9 * (frac + 0.6 / a.tries))
            r = build(out / "input.py", out, None, a.limit, a.check, job, label=f"Building {of}")
            if r.get("ok"):
                job.write(status="done", stage="done", message="3D model ready", progress=1.0, result=r | {"dir": str(out)})
                return 0
            last_err = r.get("error") or "unknown error"
            (out / "error.txt").write_text(last_err, encoding="utf-8")
            msgs += [{"role": "assistant", "content": "```python\n" + code + "```"},
                     {"role": "user", "content": FIX.format(error=last_err)}]
        raise RuntimeError(f"no working script after {a.tries} {'try' if a.tries == 1 else 'tries'}. Last error: {last_err}")
    except Cancelled:
        job.write(status="cancelled", message="Cancelled", error="Cancelled.")
        return 1
    except Exception as e:  # noqa: BLE001 - every failure is reported in the status file
        job.write(status="failed", message="Failed", error=str(e)[:1500])
        return 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--status", required=True)
    ap.add_argument("--job", required=True)
    ap.add_argument("--tries", type=int, default=3)
    ap.add_argument("--limit", type=float, default=60)
    ap.add_argument("--llm-timeout", type=float, default=600)   # seconds for the Chat model to write one script
    ap.add_argument("--no-think", dest="think", action="store_false")
    ap.add_argument("--no-check", dest="check", action="store_false")
    a = ap.parse_args()
    a.tries = max(1, min(10, a.tries))
    a.limit = max(5.0, min(1800.0, a.limit))
    a.llm_timeout = max(30.0, min(3600.0, a.llm_timeout))
    return run(a)


if __name__ == "__main__":
    sys.exit(main())
