"""Northstar voice server: Chatterbox text-to-speech with optional voice cloning (on the GPU). Which Chatterbox model
(Turbo, the original, or Multilingual) is the one picked in setup (config\\voice.json, see load_model).

Runs on the desktop in C:\\Northstar\\Engine\\audio\\voice\\.venv, listening on 127.0.0.1:8002 (the Northstar gateway
proxies to it). Started and stopped by C:\\Northstar\\Engine\\mode.ps1 voice|stop.

  GET  /health                 {"ok": true, "sr": 24000, "device": "cuda", "model": label, "language": code or null}
  GET  /voices                 {"voices": [{"name": ..., "seconds": ...}], "ref": {"min": 5, "max": 15}}
                               ref = how much of a sample this engine uses (the page sizes its recording slider by it)
  POST /voices                 {"name": str, "wav": base64 WAV}       save a reference voice (longer than ref.min seconds)
  POST /voices/delete          {"name": str}
  POST /tts                    {"text": str, "voice": str|"", "temperature": float?}
                               -> {"wav": base64 WAV, "sr": int, "seconds": float, "ms": int, "engine": "chatterbox"}
Talk mode's hearing and its CPU fallback voice are in speech_server.py (no GPU), so they work without this server.
"""
import base64
import hmac
import io
import json
import os
import re
import sys
import threading
import time
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import numpy as np
import soundfile as sf
import torch

HOST, PORT = "127.0.0.1", int(os.environ.get("NORTHSTAR_ENGINE_PORT") or 8002)
KEY = os.environ.get("NORTHSTAR_ENGINE_KEY") or ""   # given by the front door when it starts this: whoever asks has to have it
# The Northstar folder: NORTHSTAR_ROOT (set by mode.ps1), else the folder above this file's audio folder.
NORTHSTAR_ROOT = os.environ.get("NORTHSTAR_ROOT") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VOICES_DIR = os.path.join(NORTHSTAR_ROOT, "audio", "voices")
MAX_CHARS = 280            # Turbo is happiest with sentence-sized chunks
GAP_S = 0.12               # silence between chunks

os.makedirs(VOICES_DIR, exist_ok=True)
DEVICE = "cuda" if torch.cuda.is_available() else "cpu"
# Which Chatterbox model: config\voice.json, written when you pick one in setup's Your Studio step (gw\picker-audio.ps1):
# {"label", "class": "turbo" | "original" | "multilingual", "dir": folder under audio\voice\models, "language"}.
# No file: Chatterbox Turbo from the Hugging Face cache, as installs from before the picker had it.
VOICE_CFG_FILE = os.path.join(NORTHSTAR_ROOT, "config", "voice.json")
MODELS_DIR = os.path.join(NORTHSTAR_ROOT, "audio", "voice", "models")


def read_cfg():
    try:
        with open(VOICE_CFG_FILE, encoding="utf-8-sig") as f:
            d = json.load(f)
        return d if isinstance(d, dict) else {}
    except FileNotFoundError:
        return {}
    except Exception as e:  # a broken file: say so and use the default rather than not starting
        print(f"config\\voice.json can't be read ({e}); using Chatterbox Turbo", flush=True)
        return {}


def load_model(cfg):
    kind = cfg.get("class") if cfg.get("class") in ("turbo", "original", "multilingual") else "turbo"
    if kind == "multilingual":
        from chatterbox.mtl_tts import ChatterboxMultilingualTTS as cls
    elif kind == "original":
        from chatterbox.tts import ChatterboxTTS as cls
    else:
        from chatterbox.tts_turbo import ChatterboxTurboTTS as cls
    d = str(cfg.get("dir") or "")
    path = os.path.join(MODELS_DIR, d) if re.fullmatch(r"[\w.-]{1,80}", d) and d not in (".", "..") else None
    if path and os.path.isdir(path):
        try:
            return kind, cls.from_local(Path(path), DEVICE)
        except Exception as e:  # files from another Chatterbox release: let the library fetch what it reads
            print(f"could not load {path} ({type(e).__name__}: {e}); downloading what this Chatterbox release needs", flush=True)
    return kind, cls.from_pretrained(device=DEVICE)


CFG = read_cfg()
LABEL = str(CFG.get("label") or {"original": "Chatterbox", "multilingual": "Chatterbox Multilingual"}.get(CFG.get("class"), "Chatterbox Turbo"))
LANGUAGE = str(CFG.get("language") or "en").lower()
print(f"loading {LABEL} on {DEVICE} ...", flush=True)
KIND, MODEL = load_model(CFG)
SR = MODEL.sr
DEFAULT_CONDS = getattr(MODEL, "conds", None)  # the built-in voice; cloning replaces model.conds
LOCK = threading.Lock()
LOADED = None  # (path, modified time) of the cloned voice in MODEL.conds; Talk speaks one sentence per request


def ref_limits():
    """How much of a reference sample Chatterbox-Turbo uses, read from the model so a new release can't make it wrong.
    prepare_conditionals keeps the first ENC_COND_LEN (speech tokens, 16 kHz) and DEC_COND_LEN (voice decoder) samples,
    and refuses a sample of 5 s or less. (Its speaker embedding reads the whole sample, but that is a single average.)"""
    try:
        from chatterbox.models.s3tokenizer import S3_SR
        from chatterbox.models.s3gen import S3GEN_SR
        return {"min": 5, "max": round(max(MODEL.ENC_COND_LEN / S3_SR, MODEL.DEC_COND_LEN / S3GEN_SR), 1)}
    except Exception:
        return {"min": 5, "max": None}


REF = ref_limits()
print(f"ready, sample rate {SR}, uses up to {REF['max']} s of a voice sample", flush=True)


def safe_name(name):
    name = re.sub(r"[^A-Za-z0-9 _\-]", "", str(name)).strip()[:40]
    return name or None


def voice_path(name):
    n = safe_name(name)
    return os.path.join(VOICES_DIR, n + ".wav") if n else None


def chunks(text):
    """Split text into sentence-sized pieces, keeping [tags] attached."""
    text = re.sub(r"\s+", " ", text).strip()
    parts = re.split(r"(?<=[.!?…])\s+", text)
    out, cur = [], ""
    for p in parts:
        while len(p) > MAX_CHARS:  # very long sentence: break at a comma or space
            cut = max(p.rfind(", ", 0, MAX_CHARS), p.rfind(" ", 0, MAX_CHARS))
            cut = cut if cut > 40 else MAX_CHARS
            if cur:
                out.append(cur); cur = ""
            out.append(p[:cut + 1].strip()); p = p[cut + 1:].strip()
        if len(cur) + len(p) + 1 <= MAX_CHARS:
            cur = (cur + " " + p).strip()
        else:
            if cur:
                out.append(cur)
            cur = p
    if cur:
        out.append(cur)
    return [c for c in out if c]


def synthesize(text, voice, temperature):
    global LOADED
    ref = voice_path(voice) if voice else None
    if ref and not os.path.exists(ref):
        raise ValueError(f"voice '{voice}' not found")
    kwargs = {}
    if ref:
        key = (ref, os.path.getmtime(ref))
        if LOADED != key:                        # clone once, then reuse it for every chunk and every request
            MODEL.prepare_conditionals(ref)
            LOADED = key
    elif DEFAULT_CONDS is not None:
        MODEL.conds = DEFAULT_CONDS              # back to the built-in voice
        LOADED = None
    if temperature is not None:
        kwargs["temperature"] = float(temperature)
    if KIND == "multilingual":
        kwargs["language_id"] = LANGUAGE   # it speaks one language at a time
    pieces = []
    gap = np.zeros(int(SR * GAP_S), dtype=np.float32)
    for c in chunks(text):
        try:
            wav = MODEL.generate(c, **kwargs)
        except TypeError:  # signature without temperature
            kwargs.pop("temperature", None)
            wav = MODEL.generate(c, **kwargs)
        pieces.append(wav.squeeze().detach().float().cpu().numpy())
        pieces.append(gap)
    audio = np.concatenate(pieces) if pieces else np.zeros(1, dtype=np.float32)
    buf = io.BytesIO()
    sf.write(buf, audio, SR, format="WAV", subtype="PCM_16")
    return buf.getvalue(), len(audio) / SR


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        sys.stdout.write("%s %s\n" % (time.strftime("%H:%M:%S"), fmt % args))
        sys.stdout.flush()

    def send_json(self, code, obj):
        body = json.dumps(obj).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}")

    def stranger(self):
        """Another program on this computer, without the key. It gets no voices and no speech."""
        if not KEY or hmac.compare_digest((self.headers.get("Authorization") or "").encode(), f"Bearer {KEY}".encode()):
            return False
        self.close_connection = True   # what it sent is not read
        self.send_json(401, {"error": "this address needs a key"})
        return True

    def do_GET(self):
        if self.path == "/health":
            return self.send_json(200, {"ok": True, "sr": SR, "device": DEVICE, "model": LABEL, "language": LANGUAGE if KIND == "multilingual" else None})
        if self.stranger():
            return
        if self.path == "/voices":
            out = []
            for f in sorted(os.listdir(VOICES_DIR)):
                if f.lower().endswith(".wav"):
                    try:
                        info = sf.info(os.path.join(VOICES_DIR, f))
                        out.append({"name": f[:-4], "seconds": round(info.duration, 1)})
                    except Exception:
                        pass
            return self.send_json(200, {"voices": out, "ref": REF})
        self.send_json(404, {"error": "not found"})

    def do_POST(self):
        if self.stranger():
            return
        try:
            data = self.body()
        except Exception:
            return self.send_json(400, {"error": "invalid JSON"})
        try:
            if self.path == "/voices":
                path = voice_path(data.get("name"))
                if not path:
                    return self.send_json(400, {"error": "give the voice a name"})
                raw = base64.b64decode(str(data.get("wav", "")).split(",")[-1])
                audio, sr = sf.read(io.BytesIO(raw), dtype="float32", always_2d=True)
                audio = audio.mean(axis=1)
                secs = len(audio) / sr
                if secs <= REF["min"]:   # Chatterbox refuses a reference this short when it is used (prepare_conditionals)
                    return self.send_json(400, {"error": f"the sample is too short; use more than {REF['min']} seconds"})
                sf.write(path, audio, sr, subtype="PCM_16")
                return self.send_json(200, {"ok": True, "name": os.path.basename(path)[:-4], "seconds": round(secs, 1)})
            if self.path == "/voices/delete":
                path = voice_path(data.get("name"))
                if path and os.path.exists(path):
                    os.remove(path)
                return self.send_json(200, {"ok": True})
            if self.path == "/tts":
                text = str(data.get("text", "")).strip()
                if not text:
                    return self.send_json(400, {"error": "nothing to say"})
                if len(text) > 6000:
                    return self.send_json(400, {"error": "keep it under 6000 characters"})
                t0 = time.time()
                with LOCK:
                    wav, secs = synthesize(text, data.get("voice") or "", data.get("temperature"))
                return self.send_json(200, {"wav": base64.b64encode(wav).decode("ascii"), "sr": SR,
                                            "seconds": round(secs, 2), "ms": int((time.time() - t0) * 1000),
                                            "engine": "chatterbox"})
        except ValueError as e:
            return self.send_json(400, {"error": str(e)})
        except Exception as e:  # keep the server alive on model errors
            return self.send_json(500, {"error": f"{type(e).__name__}: {e}"})
        self.send_json(404, {"error": "not found"})


if __name__ == "__main__":
    ThreadingHTTPServer((HOST, PORT), Handler).serve_forever()
