"""Northstar speech server for Talk mode, CPU only: hearing (Parakeet speech-to-text) and the Kokoro voice.

Runs on the desktop in C:\\AI\\audio\\speech\\.venv (sherpa-onnx, numpy, soundfile: no torch, no GPU), listening on
127.0.0.1:8003 (the Northstar gateway proxies to it). It is not a GPU engine, so switching the GPU leaves it running:
Talk hears and can answer out loud whatever the GPU is doing. mode.ps1 speech|talk starts it, mode.ps1 stop stops it,
and it exits by itself after idleMinutes without a request (config\\talk.json, default 30; 0 = never).

  GET  /health    {"ok", "stt": {"installed", "ready", "error"}, "tts": {...}}; 503 until both have tried to load
  GET  /voices    {"kokoro": [{"id", "label", "pick"}], "cloned": [names in audio\\voices], "fallback": voice id,
                   "stt": {...}, "tts": {...}}   what Talk's voice list offers
  POST /stt       {"wav": base64 WAV, any rate}  -> {"text", "seconds", "ms"}            (stt.py)
  POST /tts       {"text", "voice": Kokoro id or "" (= the fallback voice), "speed"?, "fallback"?: why the GPU
                   voice was not used}  -> {"wav", "sr", "seconds", "ms", "engine": "kokoro", "voice", "fallback"}
"""
import base64
import hmac
import io
import json
import os
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import soundfile as sf

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # stt.py and kokoro_tts.py sit beside this file
from kokoro_tts import DEFAULT, SPEAKERS, Kokoro  # noqa: E402
from stt import SpeechToText  # noqa: E402

HOST = "127.0.0.1"
PORT = int(os.environ.get("NORTHSTAR_SPEECH_PORT") or 8003)
KEY = os.environ.get("NORTHSTAR_ENGINE_KEY") or ""   # given by the front door when it starts this: whoever asks has to have it
# The Northstar folder: NORTHSTAR_ROOT, else the folder above this file's audio folder.
NORTHSTAR_ROOT = os.environ.get("NORTHSTAR_ROOT") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VOICES_DIR = os.path.join(NORTHSTAR_ROOT, "audio", "voices")   # the cloned voices (Chatterbox), listed only


def read_config():
    """config\\talk.json (example: desktop\\config\\talk.example.json). Missing or broken = the defaults."""
    cfg = {"fallbackVoice": DEFAULT, "cpuThreads": 0, "idleMinutes": 30}
    try:
        with open(os.path.join(NORTHSTAR_ROOT, "config", "talk.json"), encoding="utf-8-sig") as f:
            got = json.load(f)
        if isinstance(got, dict):
            cfg.update({k: got[k] for k in cfg if k in got})
    except (OSError, ValueError):
        pass
    if cfg["fallbackVoice"] not in SPEAKERS:
        cfg["fallbackVoice"] = DEFAULT
    return cfg


CFG = read_config()
THREADS = int(CFG["cpuThreads"] or 0) or None
STT = SpeechToText(os.path.join(NORTHSTAR_ROOT, "audio", "stt", "parakeet"), THREADS)
TTS = Kokoro(os.path.join(NORTHSTAR_ROOT, "audio", "tts", "kokoro"), THREADS)
STATE = {"last": time.time(), "busy": 0}
STATE_LOCK = threading.Lock()


def cloned_voices():
    try:
        return sorted(f[:-4] for f in os.listdir(VOICES_DIR) if f.lower().endswith(".wav"))
    except OSError:
        return []


def read_wav(b64):
    raw = base64.b64decode(str(b64 or "").split(",")[-1])
    if not raw:
        raise ValueError("no audio")
    audio, sr = sf.read(io.BytesIO(raw), dtype="float32", always_2d=True)
    return audio.mean(axis=1), sr


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def send_json(self, code, obj):
        body = json.dumps(obj).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}")

    def handle_one_request(self):
        with STATE_LOCK:
            STATE["busy"] += 1
        try:
            super().handle_one_request()
        finally:
            with STATE_LOCK:
                STATE["busy"] -= 1
                if getattr(self, "path", "") != "/health":   # an open page asks for that every few seconds: nobody talks then
                    STATE["last"] = time.time()

    def stranger(self):
        """Another program on this computer, without the key. It can't have anything heard or said."""
        if not KEY or hmac.compare_digest((self.headers.get("Authorization") or "").encode(), f"Bearer {KEY}".encode()):
            return False
        self.close_connection = True   # what it sent is not read
        self.send_json(401, {"error": "this address needs a key"})
        return True

    def do_GET(self):
        if self.path == "/health":
            done = STT.loaded.is_set() and TTS.loaded.is_set()
            return self.send_json(200 if done else 503, {"ok": done, "stt": STT.status(), "tts": TTS.status()})
        if self.stranger():
            return
        if self.path == "/voices":
            return self.send_json(200, {"kokoro": TTS.voices(), "cloned": cloned_voices(), "fallback": CFG["fallbackVoice"],
                                        "stt": STT.status(), "tts": TTS.status()})
        self.send_json(404, {"error": "not found"})

    def do_POST(self):
        if self.stranger():
            return
        try:
            data = self.body()
            if not isinstance(data, dict):
                raise ValueError
        except ValueError:
            return self.send_json(400, {"error": "invalid JSON"})
        try:
            t0 = time.time()
            if self.path == "/stt":
                audio, sr = read_wav(data.get("wav"))
                try:
                    text = STT.transcribe(audio, sr)
                except RuntimeError as e:
                    return self.send_json(409, {"error": str(e), "stt": STT.status()})
                return self.send_json(200, {"text": text, "seconds": round(len(audio) / sr, 2),
                                            "ms": int((time.time() - t0) * 1000)})
            if self.path == "/tts":
                voice = str(data.get("voice") or "") or CFG["fallbackVoice"]
                try:
                    wav, secs, used = TTS.synthesize(data.get("text", ""), voice, data.get("speed") or 1.0)
                except RuntimeError as e:
                    return self.send_json(409, {"error": str(e), "tts": TTS.status()})
                fallback = data.get("fallback")
                return self.send_json(200, {"wav": base64.b64encode(wav).decode("ascii"), "sr": 24000,
                                            "seconds": round(secs, 2), "ms": int((time.time() - t0) * 1000),
                                            "engine": "kokoro", "voice": used,
                                            "fallback": str(fallback) if fallback else None})
        except ValueError as e:
            return self.send_json(400, {"error": str(e) or "bad request"})
        except Exception as e:  # keep the server alive on model errors
            return self.send_json(500, {"error": f"{type(e).__name__}: {e}"})
        self.send_json(404, {"error": "not found"})


def idle_exit(minutes):
    """Free the RAM (about 1.5 GB with both models) when Talk has not been used for a while."""
    while True:
        time.sleep(30)
        with STATE_LOCK:
            idle = time.time() - STATE["last"] if not STATE["busy"] else 0
        if idle > minutes * 60:
            print(f"no request for {minutes} minutes: exiting", flush=True)
            os._exit(0)


def main():
    STT.start()
    TTS.start()
    server = ThreadingHTTPServer((HOST, PORT), Handler)   # listen at once: /health says when the models are in
    if float(CFG["idleMinutes"] or 0) > 0:
        threading.Thread(target=idle_exit, args=(float(CFG["idleMinutes"]),), daemon=True).start()
    print(f"speech server on {HOST}:{PORT} (CPU only)", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
