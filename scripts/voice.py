"""Records what the helper in the corner says, and packs it into assets/buddy/voice.pack.

The voice is made up: a free speech model (Kokoro, Apache 2.0) reads the lines, and then it is made
higher, a little shaky, and it cracks now and then. Nobody's real voice is copied.

    pip install kokoro-onnx soundfile scipy pyworld
    python scripts/voice.py <folder with kokoro-v1.0.fp16.onnx and voices-v1.0.bin> <new folder>

The two files are on https://github.com/thewh1teagle/kokoro-onnx/releases. FFmpeg is needed too.
The pack has, for each line of lines.json in the same order: the number of bytes (four bytes,
little endian) and the sound as Ogg Vorbis.
"""

import json
import re
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import pyworld
import soundfile as sf
from kokoro_onnx import Kokoro
from scipy.signal import butter, sosfilt

ROOT = Path(__file__).resolve().parent.parent / "assets" / "buddy"
VOICE = "am_puck"
HIGHER, SMALLER, FASTER = 1.95, 1.2, 1.06
CONSONANTS = "bdfhjklmnprstvwzðŋɡɹʃʒθʧʤ"


def sounds(kokoro, text):
    """The text as sounds. "P-point" becomes a real stutter instead of the letter's name."""
    text = text.replace("Pista", "Peesta").replace("Ollama", "Oh-lahma").replace("PDF", "P D F")
    parts, end = [], 0
    say = lambda t: kokoro.tokenizer.phonemize(t, "en-us").strip() if t.strip() else ""
    for match in re.finditer(r"\b([A-Za-z]{1,2})-([A-Za-z']+)", text):
        start, word = match[1].lower(), match[2]
        if not word.lower().startswith(start[0]) and start != "oh":
            continue
        if start == "oh":
            continue
        parts.append(say(text[end : match.start()]))
        spoken = say(word)
        first = re.match(f"[ˈˌ]*([{CONSONANTS}]+)", spoken)
        bare = spoken.replace("ˈ", "").replace("ˌ", "")
        again = first[1][:2] + "ə" if first else re.match(r"[^ ]{1,2}", bare)[0]
        parts.append(f"{again}, {spoken}")
        end = match.end()
    parts.append(say(text[end:]))
    joined = " ".join(p for p in parts if p)
    return re.sub(r"\s+([,.!?])", r"\1", joined)


def squeaky(x, rate, seed):
    """Higher and smaller, a little shaky, and the voice cracks now and then."""
    dice = np.random.default_rng(seed)
    x = x.astype(np.float64)
    pitch, time = pyworld.dio(x, rate, f0_floor=60, f0_ceil=500, frame_period=5)
    pitch = pyworld.stonemask(x, pitch, time, rate)
    shape = pyworld.cheaptrick(x, pitch, time, rate)
    noise = pyworld.d4c(x, pitch, time, rate)

    n = len(pitch)
    knots = max(4, n // 45)
    wobble = np.interp(np.arange(n), np.linspace(0, n, knots), dice.normal(0, 0.05, knots))
    shake = 0.018 * np.sin(2 * np.pi * 6.0 * time)
    high = pitch * HIGHER * (1 + wobble + shake)
    voiced = pitch > 0
    for start in np.flatnonzero(~voiced[:-1] & voiced[1:]) + 1:
        if dice.random() < 0.16:
            length = int(dice.integers(9, 18))
            end = min(n, start + length)
            high[start:end] *= 1 + 0.38 * np.hanning(length)[: end - start]
    # A small body: everything in the spectrum moves up.
    bins = np.arange(shape.shape[1])
    small = np.array([np.interp(bins / SMALLER, bins, frame) for frame in shape])
    noise = np.array([np.interp(bins / SMALLER, bins, frame) for frame in noise])
    y = pyworld.synthesize(high, small.copy(order="C"), noise.copy(order="C"), rate, 5 / FASTER)

    y = sosfilt(butter(2, 150, "highpass", fs=rate, output="sos"), y)
    loud = np.flatnonzero(np.abs(y) > 0.01)
    y = y[max(0, loud[0] - 400) : loud[-1] + 1800]
    y[-600:] *= np.linspace(1, 0, 600)
    # Every line gets the same loudness, with soft peaks.
    y = y / np.sqrt(np.mean(y[np.abs(y) > 0.01] ** 2)) * 0.16
    return np.tanh(y * 1.1) / 1.1


def main():
    models, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    kokoro = Kokoro(str(models / "kokoro-v1.0.fp16.onnx"), str(models / "voices-v1.0.bin"))
    lines = json.loads((ROOT / "lines.json").read_text(encoding="utf-8"))

    def record(job):
        number, (name, _, text) = job
        x, rate = kokoro.create(sounds(kokoro, text), voice=VOICE, is_phonemes=True)
        wav = out / f"{name}.wav"
        sf.write(wav, squeaky(x, rate, number), rate)
        ogg = wav.with_suffix(".ogg")
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-i", wav, "-ac", "1", "-ar", "24000",
             "-c:a", "libvorbis", "-q:a", "0", "-map_metadata", "-1", ogg],
            check=True,
        )
        return ogg.read_bytes()

    with ThreadPoolExecutor(3) as pool:
        clips = list(pool.map(record, enumerate(lines)))
    pack = b"".join(struct.pack("<I", len(c)) + c for c in clips)
    (ROOT / "voice.pack").write_bytes(pack)
    print(f"{len(clips)} lines, {len(pack) / 1e6:.2f} MB")


if __name__ == "__main__":
    main()
