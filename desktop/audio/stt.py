"""Northstar speech-to-text for Talk mode: NVIDIA Parakeet TDT 0.6B v3 (INT8) through sherpa-onnx, on the CPU.

Imported by voice_server.py, which serves it as POST /stt. It uses no GPU, so it runs beside the Chat model and the
voice in Talk mode. The model folder is <Northstar folder>\\audio\\stt\\parakeet (tools\\setup-audio.ps1 downloads it;
model card: huggingface.co/nvidia/parakeet-tdt-0.6b-v3, CC-BY-4.0). Without it the voice server still speaks;
/stt then answers that speech-to-text is not installed.
"""
import os
import threading

import numpy as np

MODEL_FILES = ("encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt")
MAX_SECONDS = 60           # one spoken turn; a longer clip is refused rather than tying up the CPU
LOAD_WAIT_S = 120          # a request that arrives while the model is still loading waits this long


class SpeechToText:
    def __init__(self, model_dir, threads=None):
        self.dir = model_dir
        self.threads = threads or max(1, min(8, (os.cpu_count() or 4) // 2))
        self.rec = None
        self.error = None
        self.lock = threading.Lock()
        self.loaded = threading.Event()

    def installed(self):
        return all(os.path.isfile(os.path.join(self.dir, f)) for f in MODEL_FILES)

    def start(self):
        """Load in the background, so the voice server is up (and speaking) before speech-to-text is."""
        if not self.installed():
            self.error = "speech-to-text is not installed (run tools\\setup-audio.ps1)"
            self.loaded.set()
            return
        threading.Thread(target=self._load, daemon=True).start()

    def _load(self):
        try:
            import sherpa_onnx
            p = lambda f: os.path.join(self.dir, f)  # noqa: E731
            self.rec = sherpa_onnx.OfflineRecognizer.from_transducer(
                encoder=p("encoder.int8.onnx"), decoder=p("decoder.int8.onnx"), joiner=p("joiner.int8.onnx"),
                tokens=p("tokens.txt"), num_threads=self.threads, model_type="nemo_transducer",
                decoding_method="greedy_search")
            print(f"speech-to-text ready ({self.threads} CPU threads)", flush=True)
        except Exception as e:  # keep the voice server alive: Talk reports the reason instead
            self.error = f"speech-to-text failed to load: {type(e).__name__}: {e}"
            print(self.error, flush=True)
        finally:
            self.loaded.set()

    def status(self):
        return {"installed": self.installed(), "ready": self.rec is not None, "error": self.error}

    def transcribe(self, audio, sr):
        """audio: 1-D float32 samples in -1..1 at any sample rate (sherpa-onnx resamples to 16 kHz)."""
        if not self.loaded.wait(LOAD_WAIT_S):
            raise RuntimeError("speech-to-text is still loading; try again in a moment")
        if self.rec is None:
            raise RuntimeError(self.error or "speech-to-text is not available")
        audio = np.ascontiguousarray(audio, dtype=np.float32)
        if audio.ndim != 1 or not len(audio):
            raise ValueError("no audio")
        if len(audio) / sr > MAX_SECONDS:
            raise ValueError(f"keep a turn under {MAX_SECONDS} seconds")
        with self.lock:
            s = self.rec.create_stream()
            s.accept_waveform(int(sr), audio)
            self.rec.decode_stream(s)
            return s.result.text.strip()
