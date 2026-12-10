"""Build Beefmaster's default UI sounds from Kenney's "Interface Sounds" pack (CC0).

Download the pack from https://kenney.nl/assets/interface-sounds, unzip it, then:

    python -m venv .venv-snd && .venv-snd/Scripts/python -m pip install lameenc numpy soundfile
    .venv-snd/Scripts/python scripts/kenney-sounds.py <unzipped pack folder>

Each clip is mixed to mono, trimmed of silence, peak-normalized to about -3 dBFS (hover about 6 dB lower; the app sets
the level) and encoded as a small MP3 into apps/desktop/public/sounds/, with CREDITS.md.
The names must match SOUND_NAMES in crates/bm-app/src/sounds.rs and apps/desktop/src/lib/sound.ts.
"""

import sys
from pathlib import Path

import lameenc
import numpy as np
import soundfile as sf

PACK = "Interface Sounds"
AUTHOR = "Kenney (www.kenney.nl)"
URL = "https://kenney.nl/assets/interface-sounds"
LICENSE = "CC0 1.0 (public domain), https://creativecommons.org/publicdomain/zero/1.0/"

# App sound -> file in the pack's Audio/ folder.
PICKS = {
    # Bright, pitched and short: dominant ~7.9 kHz, ~40 ms (tick_002 had a ~800 Hz thump).
    "hover": "select_008.ogg",
    "click": "click_002.ogg",
    "tab": "select_001.ogg",
    "toggle": "toggle_001.ogg",
    "open": "open_001.ogg",
    "close": "close_001.ogg",
    "success": "confirmation_001.ogg",
    "error": "error_008.ogg",
    "notify": "glass_001.ogg",
}

# Peak level per sound before encoding (default 0.7, about -3 dBFS). Hover lands about 6 dB
# under click once encoded (the MP3 shaves its 8 kHz peak a little).
PEAK = {"hover": 0.43}

OUT = Path(__file__).resolve().parent.parent / "apps" / "desktop" / "public" / "sounds"
RATE = 44100


def prepare(path: Path, peak: float) -> np.ndarray:
    x, sr = sf.read(path, always_2d=True)
    if sr != RATE:
        raise SystemExit(f"{path.name}: expected {RATE} Hz, got {sr}")
    m = x.mean(axis=1)
    on = np.nonzero(np.abs(m) > 0.005)[0]
    pre, tail = int(RATE * 0.002), int(RATE * 0.02)
    m = m[max(0, on[0] - pre) : min(len(m), on[-1] + tail)]
    fade = min(len(m), int(RATE * 0.005))
    m[-fade:] *= np.linspace(1, 0, fade)
    return m / np.abs(m).max() * peak


def encode(m: np.ndarray) -> bytes:
    enc = lameenc.Encoder()
    enc.set_bit_rate(96)
    enc.set_in_sample_rate(RATE)
    enc.set_channels(1)
    enc.set_quality(2)
    return enc.encode((m * 32767).astype(np.int16).tobytes()) + enc.flush()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    audio = Path(sys.argv[1]) / "Audio"
    OUT.mkdir(parents=True, exist_ok=True)
    rows = []
    for name, src in PICKS.items():
        m = prepare(audio / src, PEAK.get(name, 0.7))
        data = encode(m)
        (OUT / f"{name}.mp3").write_bytes(data)
        rows.append(f"| `{name}.mp3` | `{src}` | {PACK} | {AUTHOR} | {URL} | CC0 1.0 |")
        print(f"{name}.mp3 <- {src}  {len(m) * 1000 // RATE} ms  {len(data)} bytes")
    (OUT / "CREDITS.md").write_text(
        "# Default UI sounds\n\n"
        f'From the "{PACK}" pack by {AUTHOR}: {URL}\n'
        f"License: {LICENSE}. Attribution is not required; we credit Kenney anyway.\n\n"
        "Converted by `scripts/kenney-sounds.py` (mono, trimmed, peak-normalized with hover about\n"
        "6 dB under the rest, MP3 96 kbps).\n"
        "Replace any of them by dropping an MP3 with the same name into the app's sounds folder\n"
        "(System > Sounds).\n\n"
        "| File | Original | Pack | Author | Source | License |\n"
        "| --- | --- | --- | --- | --- | --- |\n" + "\n".join(rows) + "\n",
        encoding="utf-8",
    )
