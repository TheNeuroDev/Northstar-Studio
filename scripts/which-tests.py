"""Which tests a push gets on GitHub: all of them, or only the fast ones.

    python scripts/which-tests.py      (the first job of tests.yml and engine-room.yml runs it; it needs nothing installed)

GitHub runs 20 jobs at once for a free account, and one push asks for six, about two hours of computer time. Drafts are
often stacked: each is built on the one before. Pushing such a stack asked for all six jobs once per draft, although the
draft on top holds everything the ones below it hold, so drafts waited hours behind tests of their own lower parts.

So a draft gets only "Fast tests (Windows)" when all of this is true, and all tests in every other case:
  - it is a pull request from this repository that is still a draft,
  - it does not go to the main branch,
  - it does not carry the label "all tests",
  - another open pull request of the same part is built on it. The same part: the same first word of the branch name
    (frame-look and frame-shell). The one on top runs all tests, with this draft's changes in it.
Whatever can't be found out counts as "all tests". A push to main, a ci/ branch and a run started by hand always get all.

All tests for a lower draft, before a stack is merged only up to it or whenever you want them: start both workflows by
hand on its branch (Actions > Tests > Run workflow, and the same for Engine room), or give it the label "all tests" and push.

The workflows leave this job out where the event alone says "all tests" (their `if:` repeats the first four lines of the
rule), so only a stacked draft waits for it.
"""
import json
import os
import sys
import urllib.parse
import urllib.request

LABEL = "all tests"
FAST = ["Windows"]                           # the one job a lower draft gets: "Fast tests (Windows)"
ALL = ["Windows", "Windows, no Node"]        # tests.yml's two kinds of computer


def part(branch):
    return branch.split("-")[0]


def decide(event_name, pr, main, built_on_it):
    """(all tests?, why in a sentence). pr: the pull request as GitHub's API gives it, None without one. built_on_it(): the
    branch names of the open pull requests built on this one's branch, or None when GitHub can't be asked."""
    if event_name != "pull_request" or not pr:
        return True, "All tests: this run is not for a pull request (a push to main or a ci/ branch, or started by hand)."
    head = pr.get("head") or {}
    base = pr.get("base") or {}
    branch = head.get("ref") or ""
    if not branch or (head.get("repo") or {}).get("full_name") != (base.get("repo") or {}).get("full_name"):
        return True, "All tests: the pull request comes from another repository."
    if base.get("ref") == main:
        return True, "All tests: this pull request goes to %s." % main
    if pr.get("draft") is not True:
        return True, "All tests: this pull request is ready for review."
    if LABEL in [(x or {}).get("name") for x in pr.get("labels") or []]:
        return True, 'All tests: the draft carries the label "%s".' % LABEL
    on_it = built_on_it()
    if on_it is None:
        return True, "All tests: GitHub could not say what is built on this draft."
    same = sorted(b for b in on_it if b != branch and part(b) == part(branch))
    if not same:
        return True, "All tests: no other draft of this part (%s-...) is built on %s." % (part(branch), branch)
    return False, ('Only "Fast tests (Windows)": %s is built on this draft and runs all tests with these changes in it. '
                   'For all tests here, start the workflows by hand on %s or give the draft the label "%s".'
                   % (", ".join(same), branch, LABEL))


def ask(path):
    """GitHub's answer to one question, or None."""
    url = os.environ.get("GITHUB_API_URL", "https://api.github.com") + "/repos/" + os.environ["GITHUB_REPOSITORY"] + path
    head = {"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28"}
    if os.environ.get("GH_TOKEN"):
        head["Authorization"] = "Bearer " + os.environ["GH_TOKEN"]
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=head), timeout=20) as r:
            return json.load(r)
    except Exception as e:   # no answer is an answer here: all tests
        print("GitHub did not answer %s: %s" % (path, e))
        return None


def main():
    name = os.environ.get("GITHUB_EVENT_NAME", "")
    try:
        with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as f:
            event = json.load(f)
    except Exception as e:
        event = {}
        print("No event to read: %s" % e)
    pr = event.get("pull_request")
    if name == "pull_request" and pr:
        # Asked again, because the draft state and the labels in the event are from the moment of the push.
        pr = ask("/pulls/%d" % pr["number"]) or pr

    def built_on_it():
        got = ask("/pulls?state=open&per_page=100&base=" + urllib.parse.quote(pr["head"]["ref"], safe=""))
        return None if not isinstance(got, list) else [(x.get("head") or {}).get("ref") or "" for x in got]

    everything, why = decide(name, pr, (event.get("repository") or {}).get("default_branch") or "main", built_on_it)
    print(why)
    out = "all=%s\nfast=%s\n" % ("true" if everything else "false", json.dumps(ALL if everything else FAST))
    for var, text in (("GITHUB_OUTPUT", out), ("GITHUB_STEP_SUMMARY", why + "\n")):
        if os.environ.get(var):
            with open(os.environ[var], "a", encoding="utf-8") as f:
                f.write(text)
    if not os.environ.get("GITHUB_OUTPUT"):
        print(out, end="")


if __name__ == "__main__":
    sys.exit(main())
