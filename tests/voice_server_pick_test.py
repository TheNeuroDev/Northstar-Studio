"""Which Chatterbox model audio\\voice_server.py loads: the one picked in setup (config\\voice.json, written by
gw\\picker-audio.ps1). Standard library only (torch, numpy, soundfile and chatterbox are stood in for), so any
Python 3.8+ runs it:   python tests\\voice_server_pick_test.py

Covers: no voice.json loads Chatterbox Turbo as before; a pick loads its own class from its folder; a folder name that
leaves audio\\voice\\models is ignored; files from another Chatterbox release fall back to the library's own download;
Multilingual speaks the picked language; a broken voice.json still starts.
"""

import importlib
import json
import os
import shutil
import sys
import tempfile
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SERVER = ROOT / "desktop" / "audio" / "voice_server.py"
fails = 0
calls = []


def check(ok, msg):
    global fails
    print(("  ok   " if ok else "  FAIL ") + msg)
    if not ok:
        fails += 1


class Wav:
    def squeeze(self): return self
    def detach(self): return self
    def float(self): return self
    def cpu(self): return self
    def numpy(self): return [0.0] * 10


def fake_class(kind, broken_local=False):
    class Model:
        sr = 24000
        conds = None

        @classmethod
        def from_local(cls, path, device):
            calls.append((kind, "local", str(path)))
            if broken_local:
                raise FileNotFoundError("t3_cfg.safetensors")
            return cls()

        @classmethod
        def from_pretrained(cls, device):
            calls.append((kind, "pretrained", None))
            return cls()

        def generate(self, text, **kw):
            calls.append((kind, "generate", dict(kw)))
            return Wav()
    return Model


def stub_modules(broken_local=False):
    torch = types.ModuleType("torch")
    torch.cuda = types.SimpleNamespace(is_available=lambda: False)
    np = types.ModuleType("numpy")
    np.float32 = "float32"
    np.zeros = lambda n, dtype=None: [0.0] * int(n)
    np.concatenate = lambda parts: [x for p in parts for x in p]
    sf = types.ModuleType("soundfile")
    sf.write = lambda buf, audio, sr, format=None, subtype=None: buf.write(b"RIFF")
    sf.info = lambda p: types.SimpleNamespace(duration=1.0)
    mods = {"torch": torch, "numpy": np, "soundfile": sf, "chatterbox": types.ModuleType("chatterbox")}
    for name, cls_name, kind in (("tts_turbo", "ChatterboxTurboTTS", "turbo"), ("tts", "ChatterboxTTS", "original"),
                                 ("mtl_tts", "ChatterboxMultilingualTTS", "multilingual")):
        m = types.ModuleType("chatterbox." + name)
        setattr(m, cls_name, fake_class(kind, broken_local))
        mods["chatterbox." + name] = m
    sys.modules.update(mods)


def start(root, cfg=None, raw=None, broken_local=False):
    """Imports a fresh voice_server with NORTHSTAR_ROOT = root and the given config\\voice.json."""
    calls.clear()
    os.makedirs(os.path.join(root, "config"), exist_ok=True)
    p = os.path.join(root, "config", "voice.json")
    if os.path.exists(p):
        os.remove(p)
    if cfg is not None or raw is not None:
        with open(p, "w", encoding="utf-8") as f:
            f.write(raw if raw is not None else json.dumps(cfg))
    stub_modules(broken_local)
    os.environ["NORTHSTAR_ROOT"] = root
    sys.modules.pop("voice_server", None)
    sys.path.insert(0, str(SERVER.parent))
    try:
        return importlib.import_module("voice_server")
    finally:
        sys.path.pop(0)


root = tempfile.mkdtemp(prefix="ns-voice-")
try:
    models = os.path.join(root, "audio", "voice", "models")
    for d in ("chatterbox-multilingual", "chatterbox"):
        os.makedirs(os.path.join(models, d))

    vs = start(root)
    check(calls == [("turbo", "pretrained", None)] and vs.LABEL == "Chatterbox Turbo", "no voice.json: Chatterbox Turbo, as installs from before the picker")

    vs = start(root, {"label": "Chatterbox Multilingual", "class": "multilingual", "dir": "chatterbox-multilingual", "language": "FR"})
    check(calls == [("multilingual", "local", os.path.join(models, "chatterbox-multilingual"))], "a pick loads its own class from its folder under audio\\voice\\models")
    calls.clear(); vs.synthesize("Bonjour tout le monde.", "", 0.7)
    gen = [c for c in calls if c[1] == "generate"]
    check(gen and gen[0][2].get("language_id") == "fr" and gen[0][2].get("temperature") == 0.7, "Multilingual speaks the picked language")

    vs = start(root, {"class": "original", "dir": "chatterbox"})
    calls.clear(); vs.synthesize("Hello there.", "", None)
    check(not any("language_id" in c[2] for c in calls if c[1] == "generate"), "an English-only model gets no language")

    start(root, {"class": "original", "dir": "../../config"})
    check(calls == [("original", "pretrained", None)], "a folder name that leaves audio\\voice\\models is ignored")

    start(root, {"class": "original", "dir": "chatterbox"}, broken_local=True)
    check([c[1] for c in calls] == ["local", "pretrained"], "files from another Chatterbox release: the library downloads what it reads")

    start(root, {"class": "something-new", "dir": "chatterbox"})
    check(calls and calls[0][0] == "turbo", "an unknown class falls back to Turbo")

    vs = start(root, raw="{ broken")
    check(calls == [("turbo", "pretrained", None)], "a broken voice.json still starts (Turbo)")
finally:
    shutil.rmtree(root, ignore_errors=True)

print(f"{fails} failed" if fails else "all ok")
sys.exit(1 if fails else 0)
