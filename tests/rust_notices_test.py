"""The notices file that a build of northstar.exe comes with (scripts/rust-notices.py) names every Rust library in it.

    python tests/rust_notices_test.py built/THIRD-PARTY-NOTICES.md      (needs Rust; engine-room.yml runs it after the build)

It is held against what Cargo really compiled for the release build (kept from the build, so this takes a second). And a
library that ships no text stops the script.
"""
import importlib.util
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
fails = 0


def check(what, ok, got=""):
    global fails
    fails += not ok
    print(f"  {'ok  ' if ok else 'FAIL'} {what}{'' if ok else f'   {got}'}")


text = Path(sys.argv[1]).read_text(encoding="utf-8")
own = (REPO / "THIRD-PARTY-NOTICES.md").read_text(encoding="utf-8")


def cargo(*args):
    return subprocess.run(["cargo", *args, "--locked"], cwd=REPO / "engine-room", check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def tree(edges):
    return {" ".join(m) for m in re.findall(r"^(\S+) v(\S+)", cargo("tree", "--prefix", "none", "--format", "{p}", "--edges", edges), re.M)}


crates = set()
for line in cargo("build", "--release", "--message-format=json").splitlines():
    d = json.loads(line)
    if d["reason"] == "compiler-artifact" and "custom-build" not in d["target"]["kind"]:
        where, _, what = d["package_id"].partition("#")   # ...index#name@1.0.0, or .../name#1.0.0
        crates.add(what.replace("@", " ") if "@" in what else f"{where.rsplit('/', 1)[-1]} {what}")
crates = {c for c in crates if not c.startswith(("northstar ", "engine-room "))} - (tree("normal,build") - tree("normal"))   # less what only build scripts use
listed = set(re.findall(r"^- (\S+ \d\S*): ", text, re.M))
check(f"all {len(crates)} libraries that Cargo compiled are listed, and no other", crates and crates == listed, sorted(crates ^ listed))
# The line above each license text names whose it is.
owners = {n for line in re.findall(r"^(.+):\n\n`{3,}\n", text, re.M) for n in line.split(", ")}
check("each of them has a license text", crates <= owners, sorted(crates - owners))
check("Rust's own library too", "Rust's standard library" in owners and "The Rust Standard Library is dual-licensed" in text)
for h in re.findall(r"^## .+", own, re.M):
    check(f"the repo's part is still there: {h[3:]}", text.count(f"\n{h}\n") == 1)

spec = importlib.util.spec_from_file_location("rust_notices", REPO / "scripts" / "rust-notices.py")
script = importlib.util.module_from_spec(spec)
spec.loader.exec_module(script)
with tempfile.TemporaryDirectory() as d:
    bare = [{"name": "bare", "version": "1.0.0", "license": "MIT", "repository": None, "manifest_path": str(Path(d) / "Cargo.toml")}]
    try:
        script.section(bare, "x")
        stopped = ""
    except SystemExit as e:
        stopped = str(e)
    check("a library without a license text stops the build and is named", "bare 1.0.0" in stopped, stopped)
    script.EXTRA["bare"] = "Its text"
    check("unless its text is given by hand", "bare 1.0.0:\n\n```\nIts text\n```" in script.section(bare, "x"))

print(f"{fails} failed" if fails else "all ok")
sys.exit(bool(fails))
