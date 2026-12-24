"""Northstar's CPU voice for Talk mode: Kokoro-82M v1.0 through sherpa-onnx, no GPU.

Imported by speech_server.py, which serves it as POST /tts. Talk uses it when its own voice choice is a Kokoro voice,
and as the fallback when Chatterbox-Turbo (the GPU voice with your cloned voices) is not loaded, is busy with a
Studio voice job, or fails. Kokoro has preset voices only: it cannot clone. The model folder is
<Northstar folder>\\audio\\tts\\kokoro (tools\\setup-audio.ps1 downloads it; model card:
huggingface.co/hexgrad/Kokoro-82M, Apache-2.0). The full-precision model is used on purpose: on a CPU without
fast int8 instructions the int8 one measured about 4 times slower.
"""
import io
import os
import threading

import numpy as np
import soundfile as sf

MODEL_FILES = ("model.onnx", "voices.bin", "tokens.txt", "lexicon-us-en.txt", "espeak-ng-data")
# The English voices, in the model's speaker order (its id2speaker metadata; ids 0-27 are American and British
# English). Shown in Talk's voice list; the label is what the page shows.
SPEAKERS = ["af_alloy", "af_aoede", "af_bella", "af_heart", "af_jessica", "af_kore", "af_nicole", "af_nova",
            "af_river", "af_sarah", "af_sky", "am_adam", "am_echo", "am_eric", "am_fenrir", "am_liam", "am_michael",
            "am_onyx", "am_puck", "am_santa", "bf_alice", "bf_emma", "bf_isabella", "bf_lily", "bm_daniel",
            "bm_fable", "bm_george", "bm_lewis"]
# The few that sound best (Kokoro's own grades), offered first.
PICKS = ["af_heart", "af_bella", "af_nicole", "am_michael", "am_fenrir", "am_puck", "bf_emma", "bm_george", "bm_fable"]
DEFAULT = "af_heart"
MAX_CHARS = 6000


def label(name):
    accent = {"a": "US", "b": "UK"}.get(name[0], "")
    return f"{name[3:].capitalize()} ({accent})" if accent else name


class Kokoro:
    def __init__(self, model_dir, threads=None):
        self.dir = model_dir
        self.threads = threads or max(1, min(4, (os.cpu_count() or 4) // 4))
        self.tts = None
        self.error = None
        self.lock = threading.Lock()
        self.loaded = threading.Event()

    def installed(self):
        return all(os.path.exists(os.path.join(self.dir, f)) for f in MODEL_FILES)

    def start(self):
        """Load in the background, so the speech server answers /health while it loads."""
        if not self.installed():
            self.error = "the Kokoro voice is not installed (run tools\\setup-audio.ps1)"
            self.loaded.set()
            return
        threading.Thread(target=self._load, daemon=True).start()

    def _load(self):
        try:
            import sherpa_onnx
            p = lambda f: os.path.join(self.dir, f)  # noqa: E731
            k = sherpa_onnx.OfflineTtsKokoroModelConfig(
                model=p("model.onnx"), voices=p("voices.bin"), tokens=p("tokens.txt"),
                data_dir=p("espeak-ng-data"), lexicon=p("lexicon-us-en.txt"), lang="en-us")
            cfg = sherpa_onnx.OfflineTtsConfig(
                model=sherpa_onnx.OfflineTtsModelConfig(kokoro=k, num_threads=self.threads, provider="cpu"),
                max_num_sentences=1)
            self.tts = sherpa_onnx.OfflineTts(cfg)
            print(f"Kokoro voice ready ({self.threads} CPU threads)", flush=True)
        except Exception as e:  # keep the speech server alive: Talk reports the reason instead
            self.error = f"the Kokoro voice failed to load: {type(e).__name__}: {e}"
            print(self.error, flush=True)
        finally:
            self.loaded.set()

    def status(self):
        return {"installed": self.installed(), "ready": self.tts is not None, "error": self.error}

    def voices(self):
        if self.tts is None:
            return []
        order = PICKS + [s for s in SPEAKERS if s not in PICKS]
        return [{"id": s, "label": label(s), "pick": s in PICKS} for s in order]

    def synthesize(self, text, voice, speed=1.0, wait=60):
        """Returns (WAV bytes, seconds of audio, the voice used). An unknown voice name speaks in the default voice."""
        if not self.loaded.wait(wait):
            raise RuntimeError("the Kokoro voice is still loading; try again in a moment")
        if self.tts is None:
            raise RuntimeError(self.error or "the Kokoro voice is not available")
        text = " ".join(str(text).split())
        if not text:
            raise ValueError("nothing to say")
        if len(text) > MAX_CHARS:
            raise ValueError(f"keep it under {MAX_CHARS} characters")
        voice = voice if voice in SPEAKERS else DEFAULT
        speed = min(1.5, max(0.7, float(speed or 1.0)))
        with self.lock:   # one synthesis at a time: it already uses every thread it was given
            a = self.tts.generate(text, sid=SPEAKERS.index(voice), speed=speed)
        samples = np.asarray(a.samples, dtype=np.float32)
        if not len(samples):
            raise RuntimeError("the Kokoro voice produced no audio for that text")
        buf = io.BytesIO()
        sf.write(buf, samples, a.sample_rate, format="WAV", subtype="PCM_16")
        return buf.getvalue(), len(samples) / a.sample_rate, voice
