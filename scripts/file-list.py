"""Writes files.sha256: every file a person gets with its SHA-256, which the install line (get.ps1) checks a download with.

  python scripts/file-list.py           after "git add", before the commit; adds the list to it
  python scripts/file-list.py --check   says what doesn't fit, and fails then (GitHub runs this on every pull request and on main)

It lists what git has staged and GitHub packs (.gitattributes says what), with the line endings git keeps, so it gives the same on Windows, Mac and Linux. A merge that
stops on files.sha256 needs no thinking: settle the other files, "git add" them and run this.
"""
import hashlib
import io
import pathlib
import subprocess
import sys
import tarfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAME = "files.sha256"


def git(*a, **k):
    return subprocess.run(["git", "-C", str(ROOT), *a], check=True, stdout=subprocess.PIPE, **k).stdout


packed = {m.name for m in tarfile.open(fileobj=io.BytesIO(git("archive", "--format=tar", git("write-tree").decode().strip())))}
rows = {}
for e in git("ls-files", "-s", "-z").split(b"\0"):
    if e:
        about, path = e.split(b"\t", 1)
        _mode, blob, _stage = about.split()
        if path.decode() in packed - {NAME}:
            rows[path.decode()] = blob
out = git("cat-file", "--batch", input=b"\n".join(rows.values()) + b"\n")
text, at = "", 0
for path in rows:
    end = out.index(b"\n", at)
    size = int(out[at:end].split()[2])
    text += f"{hashlib.sha256(out[end + 1:end + 1 + size]).hexdigest()}  {path}\n"
    at = end + size + 2

if "--check" in sys.argv:
    try:
        had = git("show", f":{NAME}").decode()
    except subprocess.CalledProcessError:
        had = ""
    wrong = sorted({line[66:] for line in set(had.splitlines()) ^ set(text.splitlines())})
    if had != text:
        print(f"files.sha256 doesn't fit: {', '.join(wrong) or 'the order'}. Run: python scripts/file-list.py")
        sys.exit(1)
    print(f"files.sha256 fits: {len(rows)} files")
else:
    (ROOT / NAME).write_bytes(text.encode())
    git("add", NAME)
    print(f"files.sha256: {len(rows)} files")
