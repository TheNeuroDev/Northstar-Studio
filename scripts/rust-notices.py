"""THIRD-PARTY-NOTICES.md for a built northstar.exe: the repo's own file plus the license texts of every Rust library in it.

    python scripts/rust-notices.py --out built/THIRD-PARTY-NOTICES.md      (needs Rust; engine-room.yml runs it at each build)

The list is Cargo's own (Cargo.lock, for this computer's system, without what only tests and build scripts use), and the
texts are the files each library ships, so nothing here has to be kept up by hand. A library without a license file stops
the build: put its text in EXTRA. Texts that are the same word for word are written once.
"""
import argparse
import json
import re
import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
LICENSE_FILE = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)([-_.].*)?$", re.I)
HEAD = "## Rust libraries in northstar.exe"
# The three libraries that speak to Windows' WebView2 ship no license file. This is the text in their own repository
# (github.com/wravery/webview2-rs, LICENSE), copied whole on Jan 2, 2027.
WEBVIEW2_RS = """MIT License

Copyright (c) 2021 Bill Avery

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""
# webview2-com-sys also carries the loader of Microsoft's WebView2 SDK (WebView2LoaderStatic.lib), which goes into the program.
# This is LICENSE.txt of that SDK, 1.0.3650.58, whose loader is the same file byte for byte (compared on Jan 2, 2027). Its
# NOTICE.txt is about the SDK's tools, which are not in the program.
WEBVIEW2_SDK = """Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * The name of Microsoft Corporation, or the names of its contributors
may not be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""
EXTRA = {"webview2-com": WEBVIEW2_RS, "webview2-com-macros": WEBVIEW2_RS, "webview2-com-sys": WEBVIEW2_RS + "\n\nThe loader of Microsoft's WebView2 SDK, which this library carries:\n\n" + WEBVIEW2_SDK}   # library name -> its license text, for one that ships none


def run(*cmd):
    return subprocess.run(cmd, cwd=REPO / "engine-room", check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def linked():
    """The libraries that go into the program. "cargo tree" says which: "cargo metadata" also names some that a switched-off
    feature would need. The metadata says where each one's files are."""
    tree = run("cargo", "tree", "--locked", "--edges", "normal", "--prefix", "none", "--format", "{p}")
    names = {m for m in re.findall(r"^(\S+) v(\S+)", tree, re.M)}
    meta = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))
    return sorted((p for p in meta["packages"] if (p["name"], p["version"]) in names and p["source"]), key=lambda p: (p["name"], p["version"]))


def texts(folder):
    files = sorted(f for f in Path(folder).iterdir() if f.is_file() and LICENSE_FILE.match(f.name))
    return [t for t in (f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip("\n") for f in files) if t.strip()]


class Text(HTMLParser):
    """The words of a web page, a line for each block."""
    def __init__(self):
        super().__init__()
        self.out, self.skip = [], 0

    def handle_starttag(self, tag, attrs):
        self.skip += tag in ("style", "script", "head")
        if re.fullmatch(r"h\d|p|li|div|br|summary|tr", tag):
            self.out.append("\n")

    def handle_endtag(self, tag):
        self.skip -= tag in ("style", "script", "head")

    def handle_data(self, data):
        if not self.skip:
            self.out.append(data)


def rust_own():
    """Rust's standard library is in the program too. Its licenses come with the compiler, as a web page."""
    page = Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust/COPYRIGHT-library.html"
    if not page.is_file():
        raise SystemExit(f"Rust's own license page is not where it was: {page}")
    t = Text()
    t.feed(page.read_text(encoding="utf-8"))
    return re.sub(r"\n[ \t]*(\n[ \t]*)+", "\n\n", "".join(t.out)).strip()


def section(packages, rust_text):
    by_text, missing = {}, []
    for p in packages:
        found = texts(Path(p["manifest_path"]).parent) or [t for t in [EXTRA.get(p["name"])] if t]
        if not found:
            missing.append(f"{p['name']} {p['version']} ({p['license']})")
        for t in found:   # the same words with other line breaks are the same text
            by_text.setdefault(" ".join(t.split()), (t, []))[1].append(f"{p['name']} {p['version']}")
    if missing:
        raise SystemExit("no license text in: " + ", ".join(missing) + ". Add it to EXTRA in scripts/rust-notices.py.")
    by_text["rust"] = (rust_text, ["Rust's standard library"])
    out = [HEAD, "", "Unchanged, from crates.io. The license each one names, then the texts.", ""]
    out += [f"- {p['name']} {p['version']}: {p['license'] or 'see its text'}" + (f" ({p['repository']})" if p["repository"] else "") for p in packages]
    for t, names in by_text.values():
        fence = "`" * max(3, 1 + max((len(m) for m in re.findall(r"`+", t)), default=0))
        out += ["", ", ".join(dict.fromkeys(names)) + ":", "", fence, t, fence]
    return "\n".join(out) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    out = Path(ap.parse_args().out).resolve()
    packages = linked()
    own = (REPO / "THIRD-PARTY-NOTICES.md").read_text(encoding="utf-8")
    start, end = own.index(HEAD), own.index("\n## ", own.index(HEAD))   # its place in the repo's file
    out.write_text(own[:start] + section(packages, rust_own()) + own[end:], encoding="utf-8", newline="\n")
    print(f"{out.name}: {len(packages)} Rust libraries")


if __name__ == "__main__":
    sys.exit(main())
