"""Clip's sound, read by the ffmpeg that Clip has anyway, instead of PyAV.

faster-whisper, which writes down what is said, brings PyAV along to open a video: 28 program files without a signature,
new ones with every release. Windows' Smart App Control lets such a file in only once Microsoft knows it, and blocks it
until then. One blocked file is enough, and then faster-whisper doesn't load at all (seen 2027-01-02: libvmaf of PyAV
19.2.0, a day and a half old). PyAV is used for one thing there, the function decode_audio. So setup-clip.ps1 leaves
PyAV out, and this gives faster-whisper a decode_audio that asks ffmpeg for the same numbers.

clip_run.py calls without_pyav() first. setup-clip.ps1 runs what it needs of autoclip and faster-whisper through this file:
    python -I clip_sound.py whisper <model>      fetches the Whisper model
    python -I clip_sound.py autoclip <words>     autoclip's own command
"""

from __future__ import annotations

import importlib.abc
import importlib.machinery
import os
import shutil
import subprocess
import sys
import types

FFMPEG = ["ffmpeg"]   # found in PATH: gw\\clip.ps1 and setup-clip.ps1 put Northstar's own first


def decode_audio(input_file, sampling_rate: int = 16000, split_stereo: bool = False):
    """What faster_whisper.audio.decode_audio gives: the sound as 32-bit numbers from -1 to 1, or (left, right)."""
    import numpy as np

    path = os.fspath(input_file) if isinstance(input_file, (str, os.PathLike)) else None
    # A path with a word in front ("concat:") would be a command to ffmpeg, so it is told that this is a file.
    source = "pipe:0" if path is None else "file:" + path
    exe = [shutil.which(FFMPEG[0]) or FFMPEG[0], *FFMPEG[1:]]
    done = subprocess.run(
        [*exe, "-nostdin" if path is not None else "-hide_banner", "-v", "error", "-i", source, "-map", "0:a:0", "-vn", "-f", "s16le",
         "-ac", "2" if split_stereo else "1", "-ar", str(sampling_rate), "pipe:1"],
        input=input_file.read() if path is None else None, stdin=subprocess.DEVNULL if path is not None else None,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    if not done.stdout:   # damaged places are passed over, as PyAV did: an error counts only when nothing came
        why = done.stderr.decode("utf-8", "replace").strip().splitlines()
        if done.returncode and any("matches no streams" in line for line in why):
            raise RuntimeError("This video has no sound. Clip picks moments by what is said.")
        raise RuntimeError("The video's sound could not be read." + (f" {why[-1]}" if why else ""))
    sound = np.frombuffer(done.stdout[:len(done.stdout) // 4 * 4 if split_stereo else len(done.stdout) // 2 * 2], np.int16).astype(np.float32) / 32768.0
    return (sound[0::2], sound[1::2]) if split_stereo else sound


class _Sound(importlib.abc.MetaPathFinder):
    """Puts decode_audio in place as soon as faster_whisper.audio is loaded: what loads after it takes the function from there."""

    def find_spec(self, name, path, target=None):
        if name != "faster_whisper.audio":
            return None
        spec = importlib.machinery.PathFinder.find_spec(name, path)
        if spec is not None:
            load = spec.loader.exec_module

            def exec_module(module):
                load(module)
                module.decode_audio = decode_audio
            spec.loader.exec_module = exec_module
        return spec


def without_pyav() -> None:
    """Before anything of faster-whisper is loaded. PyAV of an older installation isn't opened either."""
    if not any(isinstance(f, _Sound) for f in sys.meta_path):
        sys.modules["av"] = types.ModuleType("av", "Left out of Clip: see clip_sound.py")
        sys.meta_path.insert(0, _Sound())


if __name__ == "__main__":
    without_pyav()
    if sys.argv[1:2] == ["whisper"]:
        from faster_whisper import download_model
        print(download_model(sys.argv[2]))
    else:
        from autoclip.cli import app
        sys.argv = sys.argv[1:]
        app()
