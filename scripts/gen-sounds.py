"""Synthesize Beefmaster's default UI sounds into apps/desktop/public/sounds/*.mp3.

Original sounds, made from sine partials and a little filtered noise. Re-run after changing a
recipe; the MP3s are committed so the app does not need this script.

    python -m venv .venv-snd && .venv-snd/Scripts/python -m pip install lameenc numpy
    .venv-snd/Scripts/python scripts/gen-sounds.py

The names must match SOUND_NAMES in crates/bm-app/src/sounds.rs and apps/desktop/src/lib/sound.ts.
"""

from pathlib import Path

import lameenc
import numpy as np

RATE = 44100
OUT = Path(__file__).resolve().parent.parent / "apps" / "desktop" / "public" / "sounds"


def t(ms: float) -> np.ndarray:
    return np.arange(int(RATE * ms / 1000)) / RATE


def env(n: int, attack_ms: float, decay: float) -> np.ndarray:
    """Short linear attack, exponential decay (decay = time constant in seconds)."""
    x = np.arange(n) / RATE
    a = np.clip(x / (attack_ms / 1000), 0, 1)
    return a * np.exp(-x / decay)


def tone(freq: float, ms: float, decay: float, attack_ms: float = 2, partials=((1, 1.0),)) -> np.ndarray:
    x = t(ms)
    s = sum(w * np.sin(2 * np.pi * freq * k * x) for k, w in partials)
    return s * env(len(x), attack_ms, decay)


def sweep(f0: float, f1: float, ms: float, decay: float, attack_ms: float = 6) -> np.ndarray:
    x = t(ms)
    f = f0 * (f1 / f0) ** (x / x[-1])  # exponential glide
    phase = 2 * np.pi * np.cumsum(f) / RATE
    return (np.sin(phase) + 0.15 * np.sin(2 * phase)) * env(len(x), attack_ms, decay)


def noise(ms: float, decay: float, smooth: int = 3, seed: int = 7) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = rng.standard_normal(len(t(ms)))
    n = np.convolve(n, np.ones(smooth) / smooth, mode="same")  # take the hiss off the top
    return n * env(len(n), 0.3, decay)


def at(total_ms: float, *parts: tuple[float, np.ndarray]) -> np.ndarray:
    """Mix parts, each starting at an offset in ms."""
    out = np.zeros(len(t(total_ms)))
    for off, p in parts:
        i = int(RATE * off / 1000)
        p = p[: len(out) - i]
        out[i : i + len(p)] += p
    return out


BELL = ((1, 1.0), (2, 0.18), (3, 0.05))
SOUNDS = {
    # Very soft tick: a tiny high blip with a breath of noise.
    "hover": at(30, (0, 0.6 * tone(2600, 30, 0.006, 0.5)), (0, 0.15 * noise(20, 0.003))),
    # Click: a short tock that drops a little in pitch, with a transient.
    "click": at(60, (0, sweep(1500, 900, 60, 0.012, 0.5)), (0, 0.25 * noise(20, 0.002, 2))),
    # Tab switch: a rounder two-partial tock.
    "tab": at(90, (0, tone(700, 90, 0.022, 1, ((1, 1.0), (1.5, 0.35))))),
    # Toggle: two quick ticks, rising.
    "toggle": at(80, (0, tone(1700, 40, 0.008, 0.5)), (32, 0.8 * tone(2300, 40, 0.008, 0.5))),
    # Popup open: soft upward glide.
    "open": at(150, (0, sweep(480, 880, 150, 0.06, 8))),
    # Close: the same glide, downward.
    "close": at(130, (0, sweep(860, 470, 130, 0.05, 6))),
    # Success: two-note bell, a fifth up.
    "success": at(340, (0, tone(659.3, 200, 0.07, 3, BELL)), (90, tone(987.8, 250, 0.09, 3, BELL))),
    # Error: two low notes, a step down, slightly hollow.
    "error": at(260, (0, tone(311.1, 140, 0.06, 3, ((1, 1.0), (3, 0.2)))), (100, tone(261.6, 160, 0.07, 3, ((1, 1.0), (3, 0.2))))),
    # Notify: two bright bell notes, a fourth up.
    "notify": at(360, (0, tone(880, 200, 0.08, 2, BELL)), (110, tone(1174.7, 250, 0.1, 2, BELL))),
}


def encode(x: np.ndarray) -> bytes:
    x = x / max(1e-9, np.abs(x).max()) * 0.7  # peak about -3 dBFS; the app sets the level
    fade = min(len(x), int(RATE * 0.004))
    x[-fade:] *= np.linspace(1, 0, fade)
    pcm = (x * 32767).astype(np.int16).tobytes()
    enc = lameenc.Encoder()
    enc.set_bit_rate(96)
    enc.set_in_sample_rate(RATE)
    enc.set_channels(1)
    enc.set_quality(2)
    return enc.encode(pcm) + enc.flush()


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, x in SOUNDS.items():
        data = encode(x)
        (OUT / f"{name}.mp3").write_bytes(data)
        print(f"{name}.mp3  {len(x) * 1000 // RATE} ms  {len(data)} bytes")
