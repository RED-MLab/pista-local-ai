"""Records what the helper in the corner says, and packs it into assets/buddy/voice.pack.

The voice is made up: scripts/voice.ogg is a synthetic voice that was made younger and livelier.
A free speech model (Pocket TTS by Kyutai, CC BY 4.0) speaks every line a few times in that voice,
and the take with the most feeling wins, as long as a speech recognizer understands every word.
Nobody's real voice is copied.

    pip install sherpa-onnx soundfile scipy pyworld
    python scripts/voice.py <folder with the speech model> <folder with Whisper base.en> <new folder>

Both models are on https://github.com/k2-fsa/sherpa-onnx/releases, as
sherpa-onnx-pocket-tts-int8-2026-01-26 and sherpa-onnx-whisper-base.en. FFmpeg is needed too.
Lines that are in the new folder already are not recorded again, so delete the ones that you
don't like and start it once more with another number as SEED.

The pack has, for each line of lines.json in the same order: the number of bytes (four bytes,
little endian) and the sound as Ogg Vorbis.
"""

import difflib
import json
import os
import re
import struct
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
import pyworld
import sherpa_onnx as sherpa
import soundfile as sf
from scipy.signal import butter, sosfilt

ROOT = Path(__file__).resolve().parent.parent / "assets" / "buddy"
SEED = int(os.environ.get("SEED", 1))
TAKES = int(os.environ.get("TAKES", 5))
# How high the voice should be, in Hertz, and how many words it says in a second.
HIGH, WORDS = 225, 2.9
# What is written, and how it is spoken.
SPOKEN = {"Pista": "Peesta", "Ollama": "Oh-lahma", "PDF": "P D F", "RAM": "ram"}
SPOKEN |= {"Q4": "Q four", "Q5": "Q five", "Q8": "Q eight", "Aah!": "Ah!"}


def load(speech, hearing):
    global speaker, listener, voice
    file = lambda name: str(Path(speech) / name)
    speaker = sherpa.OfflineTts(sherpa.OfflineTtsConfig(model=sherpa.OfflineTtsModelConfig(
        pocket=sherpa.OfflineTtsPocketModelConfig(
            lm_flow=file("lm_flow.int8.onnx"),
            lm_main=file("lm_main.int8.onnx"),
            encoder=file("encoder.onnx"),
            decoder=file("decoder.int8.onnx"),
            text_conditioner=file("text_conditioner.onnx"),
            vocab_json=file("vocab.json"),
            token_scores_json=file("token_scores.json"),
        ),
        num_threads=1,
    )))
    file = lambda name: str(Path(hearing) / f"base.en-{name}")
    listener = sherpa.OfflineRecognizer.from_whisper(
        encoder=file("encoder.int8.onnx"),
        decoder=file("decoder.int8.onnx"),
        tokens=file("tokens.txt"),
        num_threads=1,
    )
    voice = sf.read(Path(__file__).with_suffix(".ogg"), dtype="float32")


def words(text):
    # The recognizer sometimes imagines a "(buzzing)" in the silence at the end.
    text = re.sub(r"\(.*?\)|\[.*?\]", " ", text.lower()).replace("-", " ")
    for number, name in {"4": "four", "5": "five", "8": "eight", "30": "thirty"}.items():
        text = re.sub(rf"\b(q?){number}(b?)\b", rf"\1 {name} \2", text)
    same = {"colour": "color", "favourite": "favorite", "practising": "practicing"}
    same |= {"paperclip": "paper clip", "olama": "ollama", "olamma": "ollama", "o lama": "ollama"}
    for one, other in same.items():
        text = text.replace(one, other)
    return re.sub(r"[^a-z' ]", " ", text).split()


def understood(x, rate, text):
    stream = listener.create_stream()
    stream.set_option("max_tokens_per_second", "14")
    stream.accept_waveform(rate, x)
    listener.decode_stream(stream)
    heard = stream.result.text.strip()
    wanted, got = words(text), words(heard)
    match = difflib.SequenceMatcher(None, wanted, got).ratio()
    # The first word is swallowed most easily.
    whole = wanted[:1] == got[:1] and wanted[-1:] == got[-1:]
    return match if whole else match - 0.06, heard


def melody(x, rate):
    """How high the voice is, and how much it goes up and down."""
    pitch, _ = pyworld.harvest(x.astype(np.float64), rate, 80, 650, 10)
    pitch = pitch[pitch > 0]
    if len(pitch) < 15:
        return None
    middle = np.median(pitch)
    return middle, (12 * np.log2(pitch / middle)).std()


def calm(x, rate, count):
    """Without silence at the ends, with time to breathe between sentences, and not too fast."""
    x = sosfilt(butter(2, 110, "highpass", fs=rate, output="sos"), x)
    x = x / np.sqrt(np.mean(x[np.abs(x) > 0.01] ** 2)) * 0.16
    x = np.tanh(x * 1.1) / 1.1
    loud = np.flatnonzero(np.abs(x) > 0.02)
    x = x[max(0, loud[0] - 400) : loud[-1] + 2000]
    x[-700:] *= np.linspace(1, 0, 700)

    # Every quiet moment gets a bit longer, but none gets very long.
    step = rate // 100
    level = np.array([np.abs(x[i : i + step]).max() for i in range(0, len(x), step)])
    quiet, parts, i = level < 0.02, [], 0
    while i < len(quiet):
        end = i
        while end < len(quiet) and quiet[end] == quiet[i]:
            end += 1
        part = x[i * step : end * step]
        if quiet[i] and end - i >= 9 and end < len(quiet):
            wanted = int(min(max(len(part) * 1.35, 0.2 * rate), 0.5 * rate))
            half = min(len(part), wanted) // 2
            pause = np.zeros(wanted)
            pause[:half], pause[-half:] = part[:half], part[-half:]
            part = pause
        parts.append(part)
        i = end
    x = np.concatenate(parts)
    speed = min(1.0, max(0.78, WORDS / (count / (len(x) / rate))))
    return x, speed


def record(job):
    number, name, text, out = job
    wav = out / f"{name}.wav"
    ogg = wav.with_suffix(".ogg")
    if ogg.exists():
        return ""
    spoken = text
    for written, said in SPOKEN.items():
        spoken = spoken.replace(written, said)
    best = None
    for take in range(TAKES + 4):
        if take >= TAKES and best and best[1] > 0.93:
            break
        wish = sherpa.GenerationConfig()
        wish.reference_audio, wish.reference_sample_rate = voice
        wish.extra = {
            "max_reference_audio_len": "12.0",
            "seed": str(SEED * 1000 + number * 20 + take),
            "temperature": "0.85",
        }
        made = speaker.generate(spoken, wish)
        x, rate = np.array(made.samples, dtype=np.float32), made.sample_rate
        if len(x) < rate // 3 or not (tune := melody(x, rate)):
            continue
        match, heard = understood(x, rate, text)
        far = abs(12 * np.log2(tune[0] / HIGH))
        score = 5 * match + 0.2 * min(tune[1], 6.5) - 0.2 * far
        if best is None or score > best[0]:
            best = (score, match, heard, tune, x)
    _, match, heard, tune, x = best
    x, speed = calm(x, rate, len(text.split()))
    sf.write(wav, x, rate)
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-i", wav, "-af", f"atempo={speed:.3f}",
         "-ac", "1", "-ar", "24000", "-c:a", "libvorbis", "-q:a", "0", "-map_metadata", "-1", ogg],
        check=True,
    )
    pace = len(text.split()) / (len(x) / rate / speed)
    return f"{match:.2f} {name}: {tune[0]:.0f} Hz ±{tune[1]:.1f}, {pace:.1f} words/s | {heard}"


def main():
    speech, hearing, out = sys.argv[1], sys.argv[2], Path(sys.argv[3])
    only = sys.argv[4:]
    out.mkdir(parents=True, exist_ok=True)
    lines = json.loads((ROOT / "lines.json").read_text(encoding="utf-8"))
    jobs = [(n, name, text, out) for n, (name, _, text) in enumerate(lines)]
    with ProcessPoolExecutor(4, initializer=load, initargs=(speech, hearing)) as pool:
        for told in pool.map(record, [j for j in jobs if not only or j[1] in only]):
            if told:
                print(told, flush=True)
    if only:
        return
    clips = [(out / f"{name}.ogg").read_bytes() for name, _, _ in lines]
    pack = b"".join(struct.pack("<I", len(c)) + c for c in clips)
    (ROOT / "voice.pack").write_bytes(pack)
    print(f"{len(clips)} lines, {len(pack) / 1e6:.2f} MB")


if __name__ == "__main__":
    main()
