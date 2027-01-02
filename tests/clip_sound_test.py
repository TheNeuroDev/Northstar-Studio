"""Clip reads a video's sound with ffmpeg and never opens PyAV (desktop\\tools\\clip_sound.py). Standard library only: faster-whisper, numpy
and ffmpeg are made up here. With the real ones, where they are: NORTHSTAR_REAL_SOUND=1 compares with PyAV's own numbers.
Exit 1 = a check failed."""
import os
import subprocess
import sys
import tempfile
import types
from pathlib import Path

bad = 0


def ok(name, yes, got=""):
    global bad
    print(f"  {'ok  ' if yes else 'FAIL'} {name}{'' if yes else '   ' + str(got)[:300]}")
    bad += not yes


tools = Path(__file__).resolve().parent.parent / "desktop" / "tools"
tmp = Path(tempfile.mkdtemp(prefix="ns-sound-"))
sys.path[:0] = [str(tools), str(tmp)]
# The shape of faster-whisper 1.2.1: audio.py opens PyAV at its top, and transcribe.py takes the function from it by name.
fw = tmp / "faster_whisper"
fw.mkdir()
(fw / "audio.py").write_text("import av\n\n\ndef decode_audio(input_file, sampling_rate=16000, split_stereo=False):\n    return av.open(input_file)\n")
(fw / "transcribe.py").write_text("from faster_whisper.audio import decode_audio\n")
(fw / "__init__.py").write_text("from faster_whisper.audio import decode_audio\nfrom faster_whisper.transcribe import decode_audio as used\n\n\ndef download_model(name):\n    return 'model ' + name\n")
(tmp / "av").mkdir()
(tmp / "av" / "__init__.py").write_text("raise ImportError('DLL load failed while importing _bundle: An Application Control policy has blocked this file.')\n")   # as on a PC where Windows blocks it
run = lambda *a: subprocess.run([sys.executable, "-c", f"import sys; sys.path[:0] = [{str(tools)!r}, {str(tmp)!r}]\n" + a[0]], capture_output=True, text=True)
r = run("import faster_whisper")
ok("with PyAV blocked, faster-whisper alone doesn't load", r.returncode and "has blocked this file" in r.stderr, r.stderr)
r = run("import clip_sound; clip_sound.without_pyav(); clip_sound.without_pyav(); import faster_whisper as f; print(f.used is clip_sound.decode_audio, f.decode_audio is clip_sound.decode_audio, f.download_model('x'), len([x for x in sys.meta_path if type(x).__name__ == '_Sound']))")
ok("through clip_sound it does, and everything in it reads sound our way", r.stdout.strip() == "True True model x 1", r.stdout + r.stderr)
r = subprocess.run([sys.executable, str(tools / "clip_sound.py"), "whisper", "tiny"], capture_output=True, text=True, env={**os.environ, "PYTHONPATH": str(tmp)})
ok("setup fetches the Whisper model the same way", r.stdout.strip() == "model tiny", r.stdout + r.stderr)

import clip_sound  # noqa: E402

(tmp / "ffmpeg.py").write_text("""import json, os, struct, sys
a = sys.argv[1:]; w = a[a.index('-i') + 1]; json.dump(a, open(os.environ['SAW'], 'w'))
if 'silent' in w: sys.stderr.write("Stream map '0:a:0' matches no streams.\\n"); sys.exit(1)
if 'broken' in w: sys.stderr.write('moov atom not found\\n'); sys.exit(1)
if w == 'pipe:0': assert sys.stdin.buffer.read() == b'a made-up video'
sys.stderr.write('a damaged frame\\n'); sys.stdout.buffer.write(struct.pack('<4h', 0, 16384, -32768, 8192) + b'x'); sys.exit(1 if 'damaged' in w else 0)
""")
os.environ["SAW"] = str(tmp / "saw.json")
clip_sound.FFMPEG = [sys.executable, str(tmp / "ffmpeg.py")]


class Numbers(list):   # as much of a numpy array as is used
    def astype(self, _): return self
    def __truediv__(self, n): return Numbers(x / n for x in self)
    def __getitem__(self, k): return Numbers(list.__getitem__(self, k)) if isinstance(k, slice) else list.__getitem__(self, k)


real = os.environ.get("NORTHSTAR_REAL_SOUND") == "1"
if not real:
    import struct
    sys.modules["numpy"] = types.SimpleNamespace(int16="h", float32="f", frombuffer=lambda b, _: Numbers(struct.unpack(f"<{len(b) // 2}h", b)))
import json  # noqa: E402

same = lambda a, b: [float(x) for x in a] == b
ok("the numbers are those between -1 and 1, and half a number at the end is left off", same(clip_sound.decode_audio("a b.mp4"), [0, .5, -1, .25]))
saw = json.loads((tmp / "saw.json").read_text())
ok("it asks for one channel at 16000, of the first sound", all(saw[saw.index(k) + 1] == v for k, v in {"-ac": "1", "-ar": "16000", "-map": "0:a:0", "-f": "s16le"}.items()), saw)
clip_sound.decode_audio(Path("concat:x.mp4"))
ok("a name can't be a command to ffmpeg", "file:concat:x.mp4" in json.loads((tmp / "saw.json").read_text()))
left, right = clip_sound.decode_audio("a.mp4", split_stereo=True)
ok("two channels come apart", same(left, [0, -1]) and same(right, [.5, .25]), (left, right))
import io  # noqa: E402

ok("an open file works too", same(clip_sound.decode_audio(io.BytesIO(b"a made-up video")), [0, .5, -1, .25]))
ok("a damaged place doesn't end it", same(clip_sound.decode_audio("damaged.mp4"), [0, .5, -1, .25]))
for name, words in {"silent.mp4": "no sound", "broken.mp4": "moov atom not found"}.items():
    try:
        clip_sound.decode_audio(name)
        ok(f"{name}: refused", False)
    except RuntimeError as e:
        ok(f"{name}: it says why", words in str(e), e)

if real:   # the real faster-whisper (its audio.py), PyAV and ffmpeg
    import importlib
    import numpy as np
    clip_sound.FFMPEG = ["ffmpeg"]
    for m in ("av", "faster_whisper", "faster_whisper.audio"):
        sys.modules.pop(m, None)
    sys.path.remove(str(tmp))
    theirs = importlib.import_module("their_audio").decode_audio
    for f in sys.argv[1:]:
        for two in (False, True):
            a, b = theirs(f, split_stereo=two), clip_sound.decode_audio(f, split_stereo=two)
            a, b = (a[0], b[0]) if two else (a, b)
            n = min(len(a), len(b))
            d = float(np.abs(a[:n] - b[:n]).max())
            ok(f"{Path(f).name}, {'two channels' if two else 'one'}: as PyAV reads it ({len(a)} and {len(b)} numbers, {d:.5f} apart at most)", abs(len(a) - len(b)) < 1600 and d < .02)
sys.exit(1 if bad else 0)
