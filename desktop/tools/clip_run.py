"""Run one autoclip job for Northstar Studio's Clip mode and report progress as JSON.

Started by the gateway (gw\\clip.ps1) with the Clip engine's own Python (C:\\\\Northstar\\\\Engine\\clip\\.venv, see
tools\\setup-clip.ps1). It does what `autoclip clip <url>` does, but writes its progress to a small
JSON file the gateway polls instead of drawing a terminal progress bar:

    {"status": "running|done|failed|cancelled", "stage": "...", "message": "...", "progress": 0.42,
     "title": "<video title>", "clips": [{"path", "title", "hook", "score", "start", "end", "rank"}],
     "error": "..."}

Cancel: create <status file>.cancel and the job stops within about a second (see watch_cancel).

Every job deletes autoclip's copy of the video and the job's work files when it ends, whatever the outcome (the
gateway copies the finished clips into Studio, then removes the exports). Uploaded videos (NORTHSTAR_CLIP_UPLOAD=1)
are moved, not copied, into autoclip's media store, and the gateway removes the upload folder.

Sources: a YouTube link, or an uploaded video. (Share links from Dropbox, Drive, OneDrive and Frame.io were
removed 2026-12-10 to keep Clip simple.)
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import shutil
import sys
import threading
import time
import traceback
from pathlib import Path

def _child_pids() -> list[int]:
    """This process's direct child processes (Windows), without starting another process to ask."""
    if os.name != "nt":
        return []
    import ctypes
    from ctypes import wintypes

    class Entry(ctypes.Structure):
        _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD), ("th32ProcessID", wintypes.DWORD),
                    ("th32DefaultHeapID", ctypes.c_size_t), ("th32ModuleID", wintypes.DWORD),
                    ("cntThreads", wintypes.DWORD), ("th32ParentProcessID", wintypes.DWORD),
                    ("pcPriClassBase", ctypes.c_long), ("dwFlags", wintypes.DWORD), ("szExeFile", ctypes.c_char * 260)]

    k = ctypes.windll.kernel32
    k.CreateToolhelp32Snapshot.restype = ctypes.c_void_p
    k.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
    k.Process32First.argtypes = k.Process32Next.argtypes = [ctypes.c_void_p, ctypes.POINTER(Entry)]
    k.CloseHandle.argtypes = [ctypes.c_void_p]
    snap = k.CreateToolhelp32Snapshot(2, 0)   # TH32CS_SNAPPROCESS
    if not snap or snap == ctypes.c_void_p(-1).value:
        return []
    me, pids = os.getpid(), []
    try:
        e = Entry()
        e.dwSize = ctypes.sizeof(Entry)
        ok = k.Process32First(snap, ctypes.byref(e))
        while ok:
            if e.th32ParentProcessID == me and e.th32ProcessID != me:
                pids.append(int(e.th32ProcessID))
            ok = k.Process32Next(snap, ctypes.byref(e))
    finally:
        k.CloseHandle(snap)
    return pids


def _kill_children() -> None:
    """End every child process (ffmpeg under yt-dlp, autoclip's ffmpeg/ffprobe) with its own children."""
    import subprocess
    for pid in _child_pids():
        try:
            subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"], capture_output=True, timeout=15,
                           creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        except Exception:  # noqa: BLE001 - already gone
            pass


def watch_cancel(cancel_path: Path, finished: threading.Event, hard_stop) -> None:
    """Stop the job within about a second of Cancel, whatever it is doing.

    autoclip only checks for cancel between pipeline steps, and the YouTube download (yt-dlp, in this process)
    never checks at all. So: interrupt the main thread (KeyboardInterrupt, caught in main() as a cancel, which
    then deletes the partial files) and end the child processes it may be waiting on, which would otherwise
    hold off the interrupt until they finish on their own. If the main thread is stuck inside native code
    (Whisper, model loading) and has not wound down after 3 seconds, hard_stop() reports the cancel and exits.
    """
    import _thread

    def run() -> None:
        while not cancel_path.exists():
            if finished.wait(0.3):
                return
        if finished.is_set():
            return
        _thread.interrupt_main()
        for _ in range(3):   # children started just after the first sweep, e.g. yt-dlp's merge step
            _kill_children()
            if finished.wait(1.0):
                return
        hard_stop()
    threading.Thread(target=run, name="cancel-watch", daemon=True).start()


def _no_thinking() -> None:
    """Ask llama-server to skip the model's thinking phase for clip picking.

    Picking moments from a transcript window is a JSON task; a reasoning model otherwise thinks for
    minutes per window first. llama-server reads chat_template_kwargs from the request body (models
    without a thinking switch ignore it). Set NORTHSTAR_CLIP_THINK=1 to keep thinking on.
    """
    if os.environ.get("NORTHSTAR_CLIP_THINK") == "1":
        return
    try:
        from openai.resources.chat.completions import AsyncCompletions
    except Exception:  # noqa: BLE001 - an openai layout change just means thinking stays on
        return
    original = AsyncCompletions.create

    async def create(self, *args, **kwargs):
        extra = dict(kwargs.pop("extra_body", None) or {})
        extra.setdefault("chat_template_kwargs", {"enable_thinking": False})
        return await original(self, *args, extra_body=extra, **kwargs)

    AsyncCompletions.create = create


def clip_words(job_id: str):
    """Returns a function giving what is said in a clip (from the job's transcript), for the page's
    "Instructions for AI" box. The transcript is deleted with the job's work folder, so it is read before that.
    Any problem just means no text: the page then works from the titles and hook."""
    try:
        from autoclip import paths
        from autoclip.pipeline.transcript import Transcript
        tr = Transcript.load(paths.job_work_dir(job_id) / "transcript.json")
    except Exception:  # noqa: BLE001
        return lambda c: ""

    def said(c) -> str:
        try:
            if c.end_word > c.start_word:
                text = tr.text_between(c.start_word, c.end_word)
            else:
                first, last = tr.indices_in_range(c.start_s, c.end_s)
                text = tr.text_between(first, last)
            return " ".join(str(text).split())[:6000]
        except Exception:  # noqa: BLE001
            return ""
    return said


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--source", default=os.environ.get("NORTHSTAR_CLIP_SOURCE", ""),
                    help="YouTube URL or local media file (default: $NORTHSTAR_CLIP_SOURCE, which the gateway sets)")
    ap.add_argument("--status", required=True, help="JSON progress file to write")
    ap.add_argument("--count", type=int, default=3)
    ap.add_argument("--style", default="")
    ap.add_argument("--ratio", default="")
    ap.add_argument("--min", type=float, default=0)
    ap.add_argument("--max", type=float, default=0)
    a = ap.parse_args()
    if not a.source:
        ap.error("no source: pass --source or set NORTHSTAR_CLIP_SOURCE")
    upload = os.environ.get("NORTHSTAR_CLIP_UPLOAD") == "1"

    status_path = Path(a.status)
    cancel_path = Path(str(status_path) + ".cancel")
    state: dict = {"status": "running", "stage": "prepare" if upload else "download",
                   "message": "Reading your video" if upload else "Fetching the video",
                   "progress": 0.0, "title": "", "clips": [], "error": None, "pid": os.getpid()}
    last = [0.0]

    def write(force: bool = False) -> None:
        now = time.monotonic()
        if not force and now - last[0] < 0.5:
            return
        last[0] = now
        tmp = status_path.with_suffix(".tmp")
        tmp.write_text(json.dumps(state), encoding="utf-8")
        # Windows refuses the swap while the gateway has the file open for a read: retry briefly.
        for attempt in range(40):
            try:
                os.replace(tmp, status_path)
                return
            except PermissionError:
                if attempt == 39:
                    if not force:
                        return   # a progress update can be skipped; the next one lands
                    raise
                time.sleep(0.05)

    write(True)
    cleanup: list[Path] = []
    # Anything this job adds to autoclip's media / work / exports folders (only one job runs at a time) goes
    # when it does not finish: a cancelled YouTube download is not in `cleanup` yet, its .part files are here.
    home = Path(os.environ.get("AUTOCLIP_HOME", Path.home() / ".autoclip"))
    before = {sub: {d.name for d in (home / sub).iterdir()} if (home / sub).is_dir() else set()
              for sub in ("media", "work", "exports")}
    finished = threading.Event()

    def leftovers() -> list[Path]:
        return [d for sub, old in before.items() if (home / sub).is_dir()
                for d in (home / sub).iterdir() if d.is_dir() and d.name not in old]

    def hard_stop() -> None:
        finished.set()
        _kill_children()
        state.update(status="cancelled", message="Cancelled", error="Cancelled.")
        for d in cleanup + leftovers():
            shutil.rmtree(d, ignore_errors=True)   # what this process still holds open, the gateway removes
        try:
            write(True)
        finally:
            os._exit(1)

    watch_cancel(cancel_path, finished, hard_stop)
    try:
        from autoclip import config, db, paths
        from autoclip.db import store
        from autoclip.db.models import Job, new_id
        from autoclip.pipeline import export, ingest, runner

        _no_thinking()
        db.init()
        settings = config.load()
        if a.count:
            settings.clips.max_clips = max(1, min(10, a.count))
        if a.style:
            settings.export.caption_style = a.style
        if a.ratio in ("9:16", "1:1", "16:9"):
            settings.export.ratio = a.ratio  # type: ignore[assignment]
        if a.min:
            settings.clips.min_duration_s = a.min
        if a.max:
            settings.clips.max_duration_s = max(a.max, settings.clips.min_duration_s + 5)

        base = 0.03   # how much of the bar getting the video takes
        if ingest.is_youtube_url(a.source):
            source = ingest.ingest_youtube(a.source, settings.ingest)
            cleanup.append(paths.source_media_dir(source.id))   # clips are copied to Studio: the download isn't needed after
        else:
            src = Path(a.source)
            source = ingest.ingest_file(src, move=upload, title=src.stem if upload else None)
            cleanup.append(paths.source_media_dir(source.id))
        store.create_source(source)
        state["title"] = source.title or ""
        state["duration"] = source.duration_s
        state.update(stage="prepare", message="Got the video", progress=base)
        write(True)

        job = store.create_job(Job(id=new_id(), source_id=source.id, provider=settings.active_provider,
                                   settings=settings.model_dump(mode="json")))
        state["job"] = job.id
        cleanup.append(paths.job_work_dir(job.id))   # transcripts, crops: only needed while the job runs

        def on_progress(ev) -> None:
            # Getting the video is the first `base` of the bar; the pipeline's own 0..1 fills the rest.
            msg = ev.message or ev.stage.label
            if msg.startswith("Finding highlights"):   # "with openai" = the local llama-server here
                msg = "Finding the best moments with your Chat model"
            state.update(stage=ev.stage.value, message=msg,
                         progress=round(base + (1 - base) * float(ev.overall), 4))
            write()

        clips = asyncio.run(runner.PipelineRunner(job, source, settings=settings, on_progress=on_progress,
                                                  is_cancelled=cancel_path.exists).run())

        out_dir = Path(os.environ.get("AUTOCLIP_HOME", Path.home() / ".autoclip")) / "exports" / job.id
        ratio = settings.export.ratio
        said = clip_words(job.id)
        found = []
        for c in clips:
            p = out_dir / export.output_filename(c.title or f"clip-{c.rank}", ratio)
            if p.exists():
                found.append({"path": str(p), "title": c.title, "hook": c.hook, "score": c.score,
                              "start": c.start_s, "end": c.end_s, "rank": c.rank,
                              "why": (c.reason or "")[:500], "said": said(c)})
        if not found:   # naming changed upstream: fall back to whatever was exported
            found = [{"path": str(p), "title": p.stem, "hook": "", "score": 0, "start": 0, "end": 0, "rank": i + 1}
                     for i, p in enumerate(sorted(out_dir.glob("*.mp4")))]
        if not found:
            raise RuntimeError("The model found no moments worth clipping in this video.")
        state.update(status="done", stage="done", message=f"{len(found)} clips ready", progress=1.0, clips=found,
                     ratio=ratio)
    except BaseException as exc:  # noqa: BLE001 - every failure must reach the page
        finished.set()
        name = type(exc).__name__
        if name == "JobCancelled" or cancel_path.exists():
            state.update(status="cancelled", message="Cancelled", error="Cancelled.")
        else:
            msg = str(exc).strip() or name
            if "Sign in to confirm" in msg or "bot" in msg.lower():
                msg = ("YouTube asked for a sign-in check. Try again later, or set ingest.cookies_from_browser "
                       "in the clip engine's home\\config.json. " + msg)
            state.update(status="failed", error=msg[:600])
            traceback.print_exc()
    finished.set()
    if state["status"] != "done":   # partial downloads, work files and exports of a failed or cancelled job
        _kill_children()   # a cancel's children may still hold their files open
        cleanup.extend(leftovers())
    for d in cleanup:   # an uploaded video is private, and downloads pile up: don't leave copies behind
        shutil.rmtree(d, ignore_errors=True)
    write(True)
    return 0 if state["status"] == "done" else 1


if __name__ == "__main__":
    sys.exit(main())
