"""Talk's CPU speech server (desktop\\audio\\speech_server.py) with the real models: the Kokoro voice speaks, Parakeet
hears what it said, and bad requests get a plain answer. No GPU. Starts its own copy on a free port, so a running
Northstar is not touched.

  <Northstar folder>\\audio\\speech\\.venv\\Scripts\\python.exe tests\\speech_server_test.py [<Northstar folder>]

The folder (default: NORTHSTAR_ROOT, else C:\\AI) must hold audio\\stt\\parakeet and audio\\tts\\kokoro
(tools\\setup-audio.ps1). Without them it prints "skipped" and exits 0. Exit 1 = a check failed.
"""
import base64
import json
import os
import re
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SERVER = os.path.join(HERE, "..", "desktop", "audio", "speech_server.py")
ROOT = sys.argv[1] if len(sys.argv) > 1 else (os.environ.get("NORTHSTAR_ROOT") or r"C:\Northstar\Engine")
fails = 0


def check(ok, what):
    global fails
    print(("ok   " if ok else "FAIL ") + what, flush=True)
    if not ok:
        fails += 1


def free_port():
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close()
    return p


def call(port, path, obj=None, raw=None, timeout=120):
    data = raw if raw is not None else (json.dumps(obj).encode() if obj is not None else None)
    req = urllib.request.Request(f"http://127.0.0.1:{port}{path}", data=data,
                                 headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def words(s):
    return re.sub(r"[^a-z ]", "", s.lower()).split()


def main():
    need = [os.path.join(ROOT, "audio", "stt", "parakeet", "encoder.int8.onnx"),
            os.path.join(ROOT, "audio", "tts", "kokoro", "model.onnx")]
    if not all(os.path.exists(p) for p in need):
        print(f"skipped: the Talk models are not installed under {ROOT} (tools\\setup-audio.ps1)")
        return 0
    port = free_port()
    env = dict(os.environ, NORTHSTAR_ROOT=ROOT, NORTHSTAR_SPEECH_PORT=str(port), PYTHONUTF8="1")
    proc = subprocess.Popen([sys.executable, "-u", SERVER], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        t0 = time.time(); code = 0; health = {}
        while time.time() - t0 < 120 and proc.poll() is None:
            try:
                code, health = call(port, "/health", timeout=5)
                if code == 200:
                    break
            except OSError:
                pass
            time.sleep(0.5)
        check(code == 200 and health["stt"]["ready"] and health["tts"]["ready"],
              f"the speech server loads both models on the CPU in {time.time() - t0:.1f} s")
        if code != 200:
            print((proc.stdout.read1(4000) if proc.poll() is not None else b"").decode(errors="replace"))
            return 1

        code, v = call(port, "/voices")
        ids = [x["id"] for x in v.get("kokoro", [])]
        check(code == 200 and "af_heart" in ids and v.get("fallback") in ids and isinstance(v.get("cloned"), list),
              f"the voice list has {len(ids)} Kokoro voices, fallback '{v.get('fallback')}'")

        line = "The quick brown fox jumps over the lazy dog while the sun sets behind the hills."
        times = []
        for i in range(3):
            code, r = call(port, "/tts", {"text": line, "voice": "", "fallback": "voice-busy"})
            times.append(r.get("ms", 0))
        check(code == 200 and r.get("engine") == "kokoro" and r.get("voice") == v.get("fallback")
              and r.get("fallback") == "voice-busy" and r.get("seconds", 0) > 2,
              f"no voice given: the fallback voice speaks ({r.get('seconds')} s of audio in {times} ms, "
              f"so {min(times) / 1000 / max(r.get('seconds', 1), 0.1):.2f} s per second of speech)")
        wav = r.get("wav", "")

        code, h = call(port, "/stt", {"wav": wav})
        got = words(h.get("text", "")); want = words(line)
        hit = sum(1 for w in want if w in got)
        check(code == 200 and hit >= int(len(want) * 0.8),
              f"Parakeet hears the Kokoro sentence: {hit} of {len(want)} words in {h.get('ms')} ms: \"{h.get('text')}\"")

        code, r = call(port, "/tts", {"text": "Good morning.", "voice": "bm_george"})
        check(code == 200 and r.get("voice") == "bm_george" and r.get("fallback") is None, "a chosen voice is used")
        code, r = call(port, "/tts", {"text": "Good morning.", "voice": "nobody"})
        check(code == 200 and r.get("voice") == v.get("fallback"), "an unknown voice speaks in the fallback voice")
        code, r = call(port, "/tts", {"text": "   "})
        check(code == 400, f"nothing to say: 400 ({r.get('error')})")
        code, r = call(port, "/tts", raw=b"{not json")
        check(code == 400, "broken JSON: 400")
        code, r = call(port, "/stt", {"wav": ""})
        check(code == 400, f"no audio: 400 ({r.get('error')})")
        code, r = call(port, "/stt", {"wav": base64.b64encode(b"not a wav").decode()})
        check(code in (400, 500) and proc.poll() is None, f"a broken WAV gets an error ({code}) and the server lives on")
    finally:
        proc.terminate()
        try:
            proc.wait(10)
        except subprocess.TimeoutExpired:
            proc.kill()
    print(f"{fails} check(s) failed" if fails else "all ok")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
