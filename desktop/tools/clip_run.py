"""Run one autoclip job for Lumen Studio's Clip mode and report progress as JSON.

Started by the gateway (gw\\clip.ps1) with the Clip engine's own Python (C:\\AI\\clip\\.venv, see
tools\\setup-clip.ps1). It does what `autoclip clip <url>` does, but writes its progress to a small
JSON file the gateway polls instead of drawing a terminal progress bar:

    {"status": "running|done|failed|cancelled", "stage": "...", "message": "...", "progress": 0.42,
     "title": "<video title>", "clips": [{"path", "title", "hook", "score", "start", "end", "rank"}],
     "error": "..."}

Cancel: create <status file>.cancel and the job stops within about a second (see watch_cancel).

Every job deletes autoclip's copy of the video and the job's work files when it ends, whatever the outcome (the
gateway copies the finished clips into Studio, then removes the exports). Uploaded videos (LUMEN_CLIP_UPLOAD=1)
are moved, not copied, into autoclip's media store, and the gateway removes the upload folder.

Share links (LUMEN_CLIP_LINK_DIR=<empty upload folder>): a Dropbox, Google Drive, OneDrive or Frame.io share link, or a
direct link to a video file. The desktop downloads it into that folder itself (so it never crosses the slow
phone/laptop link), then it is handled exactly like an upload.
"""

from __future__ import annotations

import argparse
import asyncio
import base64
import ipaddress
import json
import os
import re
import shutil
import socket
import sys
import threading
import time
import traceback
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlencode, urljoin, urlsplit, urlunsplit

VIDEO_EXT = (".mp4", ".mov", ".m4v", ".mkv", ".webm", ".avi")
LINK_MAX = 4 * 1024 ** 3
MIME_EXT = {"video/mp4": ".mp4", "video/quicktime": ".mov", "video/x-m4v": ".m4v", "video/webm": ".webm",
            "video/x-matroska": ".mkv", "video/x-msvideo": ".avi", "video/avi": ".avi"}


class LinkError(Exception):
    pass


def share_to_direct(url: str) -> tuple[str, str]:
    """Turn a share-page link into a link that answers with the file itself. Returns (url, service name)."""
    u = urlsplit(url)
    host = (u.hostname or "").lower()
    if host == "dropbox.com" or host.endswith(".dropbox.com"):
        if "/sh/" in u.path or "/scl/fo/" in u.path:
            raise LinkError("That is a Dropbox folder link. Open the video in Dropbox and copy the link to the file itself.")
        q = {k: v for k, v in parse_qs(u.query, keep_blank_values=True).items() if k not in ("dl", "raw")}
        q["dl"] = ["1"]
        return urlunsplit((u.scheme, u.netloc, u.path, urlencode(q, doseq=True), "")), "Dropbox"
    if host in ("drive.google.com", "docs.google.com", "drive.usercontent.google.com"):
        if "/folders/" in u.path:
            raise LinkError("That is a Google Drive folder link. Open the video in Drive and copy the link to the file itself.")
        m = re.search(r"/(?:file/)?d/([\w-]{10,})", u.path)
        fid = m.group(1) if m else (parse_qs(u.query).get("id") or [""])[0]
        if not re.fullmatch(r"[\w-]{10,}", fid or ""):
            raise LinkError("Could not find the file in that Google Drive link. Copy the file's share link again.")
        return f"https://drive.usercontent.google.com/download?id={fid}&export=download&confirm=t", "Google Drive"
    if host in ("1drv.ms", "onedrive.live.com") or host.endswith(".1drv.ms"):
        token = base64.urlsafe_b64encode(url.encode("utf-8")).decode("ascii").rstrip("=")
        return f"https://api.onedrive.com/v1.0/shares/u!{token}/root/content", "OneDrive"
    if host.endswith(".sharepoint.com"):
        q = parse_qs(u.query, keep_blank_values=True)
        q["download"] = ["1"]
        return urlunsplit((u.scheme, u.netloc, u.path, urlencode(q, doseq=True), "")), "OneDrive"
    return url, "the link"


FRAMEIO_HOSTS = ("f.io", "fio.co", "frame.io")
FRAMEIO_GQL = "https://api.frame.io/graphql"
UUID = r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}"


def is_frameio(url: str) -> bool:
    host = (urlsplit(url).hostname or "").lower()
    return any(host == h or host.endswith("." + h) for h in FRAMEIO_HOSTS)


def frameio_to_direct(link: str, s) -> tuple[str, str]:
    """A public Frame.io share (f.io short link, next.frame.io/share/<id>, app.frame.io/reviews/<id>) -> the original
    file's download link and name. Uses the same share calls Frame.io's own share page makes, authorised only by the
    share id. Several videos in the share: the biggest one is clipped."""
    url = link
    page = ""
    sid = None
    for _ in range(8):   # short links: follow redirects by hand (public-address check on every hop)
        m = re.search(r"/(?:share|reviews?)/(" + UUID + ")", urlsplit(url).path)
        if m:
            sid = m.group(1).lower()
            break
        if "/presentations/" in urlsplit(url).path:
            raise LinkError("That is a Frame.io presentation link. Ask for a share (review) link, or download the "
                            "video and upload it here.")
        check_public(url)
        r = s.get(url, allow_redirects=False, timeout=(20, 40))
        if r.is_redirect or r.status_code in (301, 302, 303, 307, 308):
            url = urljoin(url, r.headers.get("Location", ""))
            r.close()
            continue
        page = r.text[:300000] if r.ok else ""
        r.close()
        break
    if not sid and page:
        m = re.search(r"/(?:share|reviews?)/(" + UUID + ")", page)
        sid = m.group(1).lower() if m else None
    if not sid:
        raise LinkError("Could not find the share in that Frame.io link. Copy the share link again (Share > Copy link).")
    auth = base64.b64encode(sid.encode("ascii")).decode("ascii").rstrip("=")
    hdr = {"Content-Type": "application/json", "apollographql-client-name": "web-app",
           "x-frameio-share-authentication": auth, "Origin": "https://next.frame.io",
           "Referer": f"https://next.frame.io/share/{sid}/"}

    def gql(query: str) -> dict:
        check_public(FRAMEIO_GQL)
        r = s.post(FRAMEIO_GQL, headers=hdr, json={"query": query, "variables": {"shareId": sid}}, timeout=(20, 60))
        if r.status_code >= 400:
            raise LinkError(f"Frame.io answered HTTP {r.status_code}. Try the link again later.")
        d = r.json()
        if d.get("errors"):
            code = ((d["errors"][0].get("extensions") or {}).get("code") or "").upper()
            if code in ("NOT_FOUND", "FORBIDDEN", "UNAUTHENTICATED"):
                raise LinkError("Frame.io says that share is not public, has expired, or needs a password. Ask the "
                                "sender for an open share link, or download the video and upload it here.")
            raise LinkError("Frame.io: " + str(d["errors"][0].get("message", "unknown error"))[:200])
        return d.get("data") or {}

    def listing(kind: str, folder: str | None) -> list[str]:
        ids, after = [], None
        for _ in range(20):
            page_arg = '{first: 200' + (f', after: "{after}"' if after else "") + "}"
            fold = f', folderId: "{folder}"' if folder else ""
            q = ("query Q($shareId: ID!) { share(shareId: $shareId) { ... on Share { collectionAssets(page: "
                 + page_arg + f", assetType: {kind}{fold}) {{ pageInfo {{ endCursor hasNextPage }} nodes {{ id }} }} }} }} }}")
            ca = ((gql(q).get("share") or {}).get("collectionAssets") or {})
            ids += [n["id"] for n in ca.get("nodes") or [] if re.fullmatch(r"[\w-]{8,64}", str(n.get("id", "")))]
            pi = ca.get("pageInfo") or {}
            after = pi.get("endCursor")
            if not pi.get("hasNextPage") or not after or not re.fullmatch(r"[\w=+/-]{1,200}", after):
                break
        return ids

    files, todo, seen = [], [None], 0
    while todo and seen < 30:   # walk folders inside the share
        folder = todo.pop(0); seen += 1
        files += listing("FILE", folder)
        todo += listing("FOLDER", folder)
    if not files:
        raise LinkError("That Frame.io share has no files in it.")
    vids = []
    for i in range(0, min(len(files), 400), 50):
        ids = ", ".join(f'"{x}"' for x in files[i:i + 50])
        q = ("query Q { assets(assetIds: [" + ids + "]) { id name assetType ... on VideoAsset { media { original "
             "{ downloadUrl filesizeInBytes } } } } }")
        r = s.post(FRAMEIO_GQL, headers=hdr, json={"query": q}, timeout=(20, 60))
        for a in (r.json().get("data") or {}).get("assets") or []:
            o = ((a or {}).get("media") or {}).get("original") or {}
            vids.append((int(o.get("filesizeInBytes") or 0), o.get("downloadUrl"), str(a.get("name") or "video")))
    if not vids:
        raise LinkError("That Frame.io share has no videos in it.")
    ok = [v for v in vids if v[1]]
    if not ok:
        raise LinkError("Downloads are turned off on that Frame.io share. Ask the sender to allow downloads, or "
                        "download it in Frame.io and upload it here.")
    size, dl, name = max(ok, key=lambda v: v[0])
    return dl, name


def check_public(url: str) -> None:
    """Refuse links to this network (localhost, the LAN, the tailnet): only the public internet."""
    u = urlsplit(url)
    if u.scheme != "https" or not u.hostname:
        raise LinkError("Only https links work.")
    try:
        infos = socket.getaddrinfo(u.hostname, u.port or 443, proto=socket.IPPROTO_TCP)
    except OSError as exc:
        raise LinkError(f"Could not find {u.hostname}. Check the link.") from exc
    for info in infos:
        ip = ipaddress.ip_address(info[4][0].split("%")[0])
        if not ip.is_global:
            raise LinkError("That link points inside your own network. Use a public share link.")


def _file_name(resp, url: str, mime: str) -> str:
    cd = resp.headers.get("Content-Disposition", "")
    m = re.search(r"filename\*\s*=\s*[\w-]+''([^;]+)", cd, re.I) or re.search(r'filename\s*=\s*"([^"]+)"', cd, re.I) \
        or re.search(r"filename\s*=\s*([^;]+)", cd, re.I)
    name = unquote(m.group(1).strip()) if m else unquote(Path(urlsplit(url).path).name)
    name = re.sub(r'[<>:"/\\|?*\x00-\x1f]', "", name).strip(" .")
    stem, ext = os.path.splitext(name)
    if ext.lower() not in VIDEO_EXT:
        ext = MIME_EXT.get(mime)
        if not ext:
            if mime.startswith(("text/", "image/", "audio/", "application/pdf", "application/json")):
                raise LinkError("That link is not a video file.")
            ext = ".mp4"   # octet-stream and friends: ffprobe checks it next
        stem = name if name else "video"
    return (stem[:80].strip(" .") or "video") + ext.lower()


def download_link(link: str, folder: Path, state: dict, write, cancelled) -> Path:
    """Download a share link into folder; returns the finished file."""
    import requests

    s = requests.Session()
    s.headers["User-Agent"] = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36"
    fio_name = None
    if is_frameio(link):
        state.update(stage="download", message="Opening the Frame.io share", progress=0.0)
        write(True)
        url, fio_name = frameio_to_direct(link, s)
        service = "Frame.io"
    else:
        url, service = share_to_direct(link)
    state.update(stage="download", message=f"Connecting to {service}", progress=0.0)
    write(True)
    resp = None
    for _ in range(12):   # follow redirects by hand so every hop gets the public-address check
        check_public(url)
        resp = s.get(url, stream=True, allow_redirects=False, timeout=(20, 90))
        if resp.is_redirect or resp.status_code in (301, 302, 303, 307, 308):
            url = urljoin(url, resp.headers.get("Location", ""))
            resp.close()
            continue
        mime = resp.headers.get("Content-Type", "").split(";")[0].strip().lower()
        if mime == "text/html" and service == "Google Drive":
            # Big Drive files answer with a "can't scan for viruses" page first; its form carries the real link.
            page = resp.text[:200000]
            resp.close()
            form = re.search(r'<form[^>]+id="download-form"[^>]+action="([^"]+)"(.*?)</form>', page, re.S)
            if not form:
                raise LinkError("Google Drive did not hand over the file. Make sure it is shared with "
                                "\"Anyone with the link\".")
            fields = dict(re.findall(r'<input[^>]+name="([^"]+)"[^>]+value="([^"]*)"', form.group(2)))
            url = form.group(1).replace("&amp;", "&") + "?" + urlencode(fields)
            service = "Google Drive "   # trailing space: only retry this page once
            continue
        break
    else:
        raise LinkError("That link redirected too many times.")
    if resp.status_code in (401, 403, 404):
        raise LinkError(f"{service.strip()} said no (HTTP {resp.status_code}). Make sure the link is shared with "
                        "\"Anyone with the link\" and has not expired.")
    if resp.status_code >= 400:
        raise LinkError(f"{service.strip()} answered HTTP {resp.status_code}. Try the link again later.")
    mime = resp.headers.get("Content-Type", "").split(";")[0].strip().lower()
    if mime == "text/html":
        raise LinkError("That link opens a web page, not a video. Use a share link to the video file itself, "
                        "shared with \"Anyone with the link\".")
    size = int(resp.headers.get("Content-Length") or 0)
    if size > LINK_MAX:
        raise LinkError("Videos up to 4 GB. Trim it or export it smaller first.")
    if size and shutil.disk_usage(folder).free < size * 3 + 5 * 1024 ** 3:
        raise LinkError("Not enough free space on the desktop for this video and its clips.")
    name = _file_name(resp, url, mime)
    if fio_name:   # Frame.io's storage links carry no useful name: use the one shown in the share
        stem, ext = os.path.splitext(re.sub(r'[<>:"/\\|?*\x00-\x1f]', '', fio_name).strip(' .'))
        name = (stem[:80].strip(' .') or 'video') + (ext.lower() if ext.lower() in VIDEO_EXT else Path(name).suffix)
    state["title"] = Path(name).stem
    final = folder / name
    tmp = folder / (name + ".lumen-upload")
    got = 0
    t0 = time.monotonic()
    where = service.strip()
    with open(tmp, "wb") as fh:
        for chunk in resp.iter_content(4 * 1024 * 1024):
            if not chunk:
                continue
            fh.write(chunk)
            got += len(chunk)
            if got > LINK_MAX:
                raise LinkError("Videos up to 4 GB. Trim it or export it smaller first.")
            if cancelled():
                raise LinkError("Cancelled.")
            rate = got / max(0.5, time.monotonic() - t0) / 1024 ** 2
            mb = got / 1024 ** 2
            msg = f"Downloading from {where}: {mb:,.0f} of {size / 1024 ** 2:,.0f} MB ({rate:.1f} MB/s)" if size \
                else f"Downloading from {where}: {mb:,.0f} MB ({rate:.1f} MB/s)"
            state.update(message=msg, progress=round(0.1 * (got / size if size else 0), 4))
            write()
    resp.close()
    if got < 1024 or (size and got != size and not resp.headers.get("Content-Encoding")):
        raise LinkError("The download was cut off. Try again.")
    os.replace(tmp, final)
    return final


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
    without a thinking switch ignore it). Set LUMEN_CLIP_THINK=1 to keep thinking on.
    """
    if os.environ.get("LUMEN_CLIP_THINK") == "1":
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
    ap.add_argument("--source", default=os.environ.get("LUMEN_CLIP_SOURCE", ""),
                    help="YouTube URL or local media file (default: $LUMEN_CLIP_SOURCE, which the gateway sets)")
    ap.add_argument("--status", required=True, help="JSON progress file to write")
    ap.add_argument("--count", type=int, default=3)
    ap.add_argument("--style", default="")
    ap.add_argument("--ratio", default="")
    ap.add_argument("--min", type=float, default=0)
    ap.add_argument("--max", type=float, default=0)
    a = ap.parse_args()
    if not a.source:
        ap.error("no source: pass --source or set LUMEN_CLIP_SOURCE")
    link_dir = os.environ.get("LUMEN_CLIP_LINK_DIR", "")
    upload = os.environ.get("LUMEN_CLIP_UPLOAD") == "1" or bool(link_dir)

    status_path = Path(a.status)
    cancel_path = Path(str(status_path) + ".cancel")
    state: dict = {"status": "running", "stage": "prepare" if upload and not link_dir else "download",
                   "message": "Reading your video" if upload and not link_dir else "Fetching the video",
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
        if link_dir:
            src = download_link(a.source, Path(link_dir), state, write, cancel_path.exists)
            base = 0.1
            state.update(stage="prepare", message="Reading your video", progress=base)
            write(True)
            source = ingest.ingest_file(src, move=True, title=src.stem)
            cleanup.append(paths.source_media_dir(source.id))
        elif ingest.is_youtube_url(a.source):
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
                       "in C:\\AI\\clip\\home\\config.json. " + msg)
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
