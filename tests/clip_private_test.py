"""What a Clip job leaves on the disk: nothing that says what a video is about, however the job ends.

autoclip, Clip's engine, writes each clip's title, its first words and why it was picked, and the video's name, into a
database of its own. Nobody reads it after the job, and it lies outside the encrypted store. This runs the real
tools\\clip_run.py on the real database part of the very autoclip that tools\\setup-clip.ps1 installs (fetched here,
1 MB); only the parts that need a graphics card or a video are made up.

    python tests/clip_private_test.py       # Python 3.11 or newer, nothing else. Exits with 3 when GitHub can't be reached.
NORTHSTAR_AUTOCLIP_ZIP: a copy of that autoclip's ZIP, to run without the internet.
"""
import io
import json
import os
import re
import runpy
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RUN = REPO / "desktop" / "tools" / "clip_run.py"
WORDS = {"title": "Grandma sells the blue boat", "hook": "Nobody knew about the boat", "why": "She cries when she says it",
         "said": "I never told your father what it cost", "name": "Family dinner in May"}
fails = 0


def check(what, ok):
    global fails
    print(("  ok   " if ok else "  FAIL ") + what)
    fails += not ok


# The parts of autoclip that are made up. The runner does with the database what autoclip's own does.
STAND_INS = {
    "config.py": """
class _O:
    def __init__(self, **k): self.__dict__.update(k)
class _S(_O):
    active_provider = 'openai'
    def model_dump(self, mode=''): return {}
def load(): return _S(clips=_O(max_clips=3, min_duration_s=20, max_duration_s=75), export=_O(ratio='9:16', caption_style='bold_pop'))
""",
    "pipeline/__init__.py": "",
    "pipeline/transcript.py": """
class Transcript:
    @classmethod
    def load(cls, p): t = cls(); t.text = p.read_text(encoding='utf-8'); return t
    def text_between(self, a, b): return self.text
""",
    "pipeline/export.py": "def output_filename(title, ratio): return title.replace(' ', '-').lower() + '_9x16.mp4'\n",
    "pipeline/ingest.py": """
import shutil
from .. import paths
from ..db.models import Source, new_id
def ingest_file(src, move=False, title=''):
    i = new_id(); d = paths.source_media_dir(i); d.mkdir(parents=True); shutil.move(str(src), str(d / src.name))
    return Source(id=i, type='upload', path=str(d / src.name), title=title, filename=src.name, duration_s=60)
""",
    "pipeline/runner.py": """
import asyncio, os, time
from .. import paths
from ..db import store
from ..db.models import Clip, Export, Transcript, new_id
from . import export
W = %r
class PipelineRunner:
    def __init__(self, job, source, settings=None, on_progress=None, is_cancelled=None): self.job = job
    async def run(self):
        end = os.environ['TEST_END']; j = self.job.id
        store.update_job(j, status='running')
        w = paths.job_work_dir(j); w.mkdir(parents=True); (w / 'transcript.json').write_text(W['said'], encoding='utf-8')
        store.upsert_transcript(Transcript(job_id=j, json_path=str(w / 'transcript.json')))
        clips = [Clip(id=new_id(), job_id=j, start_s=1, end_s=9, rank=1, end_word=5, title=W['title'], hook=W['hook'], reason=W['why'])]
        store.replace_clips(j, clips)
        print('half way', flush=True)
        if end == 'fails': raise RuntimeError('the model stopped')
        while end == 'waits': await asyncio.sleep(0.05)
        while end == 'stuck': time.sleep(0.05)
        if end == 'killed': os._exit(9)
        d = paths.root() / 'exports' / j; d.mkdir(parents=True); p = d / export.output_filename(W['title'], '9:16'); p.write_bytes(b'mp4')
        store.create_export(Export(id=new_id(), clip_id=clips[0].id, path=str(p)))
        return clips
""" % (WORDS,),
}


def fetch():
    """autoclip's ZIP, at the commit that setup-clip.ps1 installs."""
    if os.environ.get("NORTHSTAR_AUTOCLIP_ZIP"):
        return Path(os.environ["NORTHSTAR_AUTOCLIP_ZIP"]).read_bytes()
    commit = re.search(r"\$Commit = '([0-9a-f]{40})'", (REPO / "desktop/tools/setup-clip.ps1").read_text(encoding="utf-8")).group(1)
    for left in (2, 1, 0):
        try:
            return urllib.request.urlopen(f"https://codeload.github.com/artbyjazi/autoclip/zip/{commit}", timeout=60).read()
        except OSError as e:
            print(f"  autoclip could not be fetched: {e}")
            if left:
                time.sleep(5)
    sys.exit(3)


def put_together(to):
    with zipfile.ZipFile(io.BytesIO(fetch())) as z:
        for n in z.namelist():
            m = re.search(r"/autoclip/(__init__\.py|paths\.py|db/\w+\.py)$", n)
            if m:
                f = to / "autoclip" / m.group(1)
                f.parent.mkdir(parents=True, exist_ok=True)
                f.write_bytes(z.read(n))
    for n, text in STAND_INS.items():
        f = to / "autoclip" / n
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")


def says(folder):
    """The files below `folder` that hold any of the words, or have them in their name."""
    found = []
    for f in folder.rglob("*"):
        text = f.name.encode() + (f.read_bytes() if f.is_file() else b"")
        if any(w.encode() in text or w.replace(" ", "-").lower().encode() in text for w in WORDS.values()):
            found.append(f.relative_to(folder).as_posix())
    return sorted(found)


def job(lib, top, end):
    """One job from start to end. Returns autoclip's folder and what the status file says."""
    home = top / end
    home.mkdir()
    (home / "config.json").write_text("{}", encoding="utf-8")
    video = top / (WORDS["name"] + ".mp4")
    video.write_bytes(b"a video")
    status = home / "status-t1.json"
    start = ("import sys, runpy; sys.path.insert(0, sys.argv[1]); sys.argv = sys.argv[2:]; "
             "runpy.run_path(sys.argv[0], run_name='__main__')")
    p = subprocess.Popen([sys.executable, "-I", "-u", "-c", start, str(lib), str(RUN), "--status", str(status), "--count", "1"],
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                         env={**os.environ, "AUTOCLIP_HOME": str(home), "NORTHSTAR_CLIP_SOURCE": str(video), "TEST_END": end})
    seen = ""
    while "half way" not in seen:
        line = p.stdout.readline()
        if not line:
            break
        seen += line
    check(f"{end}: the job wrote its clips down", "half way" in seen)
    if end in ("waits", "stuck"):
        check("while it runs the words are in the job's own work folder, not beside it",
              [f for f in says(home) if not f.startswith(("work/", "media/", "status-"))] == [])   # the status file is the gateway's
        Path(f"{status}.cancel").write_text("cancel", encoding="utf-8")
    try:
        seen += p.communicate(timeout=30)[0]
    except subprocess.TimeoutExpired:
        p.kill()
        seen += p.communicate()[0]
        check(f"{end}: it stops by itself", False)
    s = json.loads(status.read_text(encoding="utf-8"))
    if end == "done" and s["status"] != "done":
        print(seen)
    s["said"] = seen   # what the job printed
    status.unlink()   # the gateway's to read and remove
    return home, s


if os.name == "nt":
    # A cancel looks for the job's child processes from two threads at once. They got in each other's way, and the job died
    # before it had cleaned up or said that it was cancelled.
    look, wrong = runpy.run_path(str(RUN))["_child_pids"], []

    def often():
        for _ in range(150):
            try:
                look()
            except Exception as e:  # noqa: BLE001
                wrong.append(repr(e))
    threads = [threading.Thread(target=often) for _ in range(4)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    check(f"two looks for child processes at once don't disturb each other{': ' + wrong[0] if wrong else ''}", not wrong)

with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
    top = Path(tmp).resolve()
    lib = top / "lib"
    put_together(lib)
    home, s = job(lib, top, "done")
    c = (s["clips"] or [{}])[0]
    check("a finished job hands over its clips with all their words",
          s["status"] == "done" and (c.get("title"), c.get("hook"), c.get("why"), c.get("said")) == (WORDS["title"], WORDS["hook"], WORDS["why"], WORDS["said"]))
    left = [f for f in says(home) if not f.startswith("exports/")]   # the finished clips: the gateway moves them into Studio
    check(f"and leaves no word of them on the disk{': ' + ', '.join(left) if left else ''}", not left)
    for end, want in (("fails", "failed"), ("waits", "cancelled")):
        home, s = job(lib, top, end)
        check(f"{end}: it says so", s["status"] == want)
        if s["status"] != want:
            print(s["said"])
        left = says(home)
        check(f"{end}: no word left{': ' + ', '.join(left) if left else ''}", not left)
    # Stuck inside Whisper when it is cancelled, or ended from outside: Windows deletes no file that is still open, so the gateway
    # clears these folders once the job is over (gw\clip.ps1 Clip-DropLeftovers, see music_leftovers_test.ps1) and at its start.
    for end in ("stuck", "killed"):
        home, s = job(lib, top, end)
        left = [f for f in says(home) if not f.startswith(("work/", "media/", "exports/"))]
        check(f"{end}: what is left lies only in the folders that the gateway clears{': ' + ', '.join(left) if left else ''}", not left)
    check("and the settings stay", (home / "config.json").exists())

print(f"clip_private_test: {fails} failed" if fails else "clip_private_test: all passed")
sys.exit(1 if fails else 0)
