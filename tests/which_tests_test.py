"""Which tests a push gets on GitHub (scripts/which-tests.py): only a lower draft of a stack gets the fast ones alone.

    python tests/which_tests_test.py      (needs nothing installed; tests.yml and engine-room.yml run it before they decide)

Every doubt has to end in "all tests": a wrong "only fast" would let a draft look tested that was not.
"""
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("which_tests", REPO / "scripts" / "which-tests.py")
wt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wt)
fails = 0


def check(what, ok, got=""):
    global fails
    print(("ok    " if ok else "FAIL  ") + what + ("" if ok else "   got: %r" % (got,)))
    fails += 0 if ok else 1


def draft(branch="frame-look", base="frame-live", **more):
    pr = {"number": 7, "draft": True, "labels": [],
          "head": {"ref": branch, "repo": {"full_name": "someone/studio"}},
          "base": {"ref": base, "repo": {"full_name": "someone/studio"}}}
    pr.update(more)
    return pr


def never():
    raise AssertionError("GitHub was asked although the answer was clear without it")


def says(event, pr, on_it=never):
    return wt.decide(event, pr, "main", on_it if callable(on_it) else (lambda: on_it))


# The one case that gets only the fast tests.
got = says("pull_request", draft(), ["frame-shell"])
check("a draft with a draft of its own part on top gets only the fast tests", got[0] is False, got)
check("... and the sentence names the draft on top and the two ways to get all tests",
      "frame-shell" in got[1] and "frame-look" in got[1] and wt.LABEL in got[1], got)

# Everything else gets all tests.
check("a push to main gets all tests", says("push", None)[0] is True)
check("a run started by hand gets all tests", says("workflow_dispatch", None)[0] is True)
check("a pull request event without a pull request gets all tests", says("pull_request", None)[0] is True)
check("the top of a stack (nothing on it) gets all tests", says("pull_request", draft(), [])[0] is True)
check("the top of a part gets all tests when only another part is built on it",
      says("pull_request", draft("frame-shell", "frame-look"), ["chat-search", "manage-page"])[0] is True)
check("a draft that goes to main gets all tests, whatever is built on it",
      says("pull_request", draft(base="main"))[0] is True)
check("a pull request that is ready for review gets all tests", says("pull_request", draft(draft=False))[0] is True)
check("a pull request that does not say whether it is a draft gets all tests",
      says("pull_request", {k: v for k, v in draft().items() if k != "draft"})[0] is True)
check('the label "all tests" gets all tests', says("pull_request", draft(labels=[{"name": "all tests"}]))[0] is True)
check("another label changes nothing", says("pull_request", draft(labels=[{"name": "bug"}]), ["frame-shell"])[0] is False)
check("when GitHub can't say what is built on it: all tests", says("pull_request", draft(), None)[0] is True)
fork = draft()
fork["head"]["repo"] = {"full_name": "stranger/studio"}
check("a pull request from another repository gets all tests", says("pull_request", fork)[0] is True)
gone = draft()
gone["head"]["repo"] = None
check("... also when that repository is gone", says("pull_request", gone)[0] is True)
check("a pull request built on its own branch name does not count as its own top",
      says("pull_request", draft(), ["frame-look"])[0] is True)
check("a branch without a dash is its own part: only the very same word on top counts",
      says("pull_request", draft("frame"), ["frame-shell"])[0] is False and says("pull_request", draft("frame"), ["framework"])[0] is True)

# The script as the workflow runs it, with GitHub unreachable: it must still answer, and with "all tests".
with tempfile.TemporaryDirectory() as d:
    d = Path(d)
    (d / "event.json").write_text(json.dumps({"pull_request": draft(), "repository": {"default_branch": "main"}}), encoding="utf-8")
    env = dict(os.environ, GITHUB_EVENT_NAME="pull_request", GITHUB_EVENT_PATH=str(d / "event.json"), GITHUB_REPOSITORY="someone/studio",
               GITHUB_API_URL="http://127.0.0.1:9", GITHUB_OUTPUT=str(d / "out.txt"), GITHUB_STEP_SUMMARY=str(d / "sum.md"))
    env.pop("GH_TOKEN", None)
    r = subprocess.run([sys.executable, str(REPO / "scripts" / "which-tests.py")], env=env, stdout=subprocess.PIPE, encoding="utf-8")
    out = (d / "out.txt").read_text(encoding="utf-8") if (d / "out.txt").exists() else ""
    check("with GitHub unreachable the script ends well and says all tests", r.returncode == 0 and "all=true\n" in out, (r.returncode, out, r.stdout))
    check("... and hands tests.yml both kinds of computer", 'fast=["Windows", "Windows, no Node"]\n' in out, out)
    check("... and says why on the run's page", "All tests" in ((d / "sum.md").read_text(encoding="utf-8") if (d / "sum.md").exists() else ""))

    (d / "event.json").write_text("{}", encoding="utf-8")
    (d / "out.txt").unlink()
    env["GITHUB_EVENT_NAME"] = "push"
    r = subprocess.run([sys.executable, str(REPO / "scripts" / "which-tests.py")], env=env, stdout=subprocess.PIPE, encoding="utf-8")
    check("a push says all tests", r.returncode == 0 and "all=true\n" in (d / "out.txt").read_text(encoding="utf-8"), r.stdout)

print("\n%s" % ("%d FAILED" % fails if fails else "all passed"))
sys.exit(1 if fails else 0)
