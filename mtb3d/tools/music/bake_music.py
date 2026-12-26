"""Macht aus einem Musikstück eine nahtlose Schleife für einen Trail.

Sucht die Stelle, an der das Stück am besten wieder in seinen Anfang passt, blendet dort über,
gleicht die Lautheit an und schreibt eine MP3. Das Spiel wiederholt von `FADE` Sekunden nach dem
Anfang bis `TAIL` Sekunden vor dem Ende (`crates/game/src/sound.rs`).

Aufruf aus mtb3d/:
uv run --with numpy --with imageio-ffmpeg tools/music/bake_music.py <stück.mp3> content/music/<trail>.mp3
"""

import re
import subprocess
import sys

import imageio_ffmpeg
import numpy as np

RATE = 48_000
FADE, TAIL = 2.0, 0.5
LOUDNESS = -16.0
HOP = 240  # 5 ms


def ffmpeg(*args, data=None):
    command = [imageio_ffmpeg.get_ffmpeg_exe(), "-hide_banner", "-nostats", "-y", *args]
    return subprocess.run(command, input=data, capture_output=True, check=True)


def onsets(x):
    """Anstieg der Lautstärke in 24 Tonbereichen, alle 5 ms."""
    frames = np.lib.stride_tricks.sliding_window_view(x, 2048)[::HOP] * np.hanning(2048)
    power = np.abs(np.fft.rfft(frames)) ** 2
    edges = np.unique(np.geomspace(2, 700, 25).astype(int))
    bands = np.log1p(np.add.reduceat(power, edges, axis=1)[:, :-1])
    return np.maximum(np.diff(bands, axis=0), 0)


def beat_length(features):
    """Abstand der Schläge in Schritten von 5 ms, genau genug über das ganze Stück."""
    x = features.sum(1)
    x = x - x.mean()
    n = len(x)
    spectrum = np.abs(np.fft.rfft(x, 2 * n)) ** 2
    similar = np.fft.irfft(spectrum)[:n] / np.arange(n, 0, -1)
    # Alle vier Schläge, 4 bis 56 Schläge weit. 67 bis 200 Schläge je Minute.
    steps = np.arange(4, 60, 4)
    return max(
        np.arange(60, 180, 0.05),
        key=lambda b: sum(similar[round(j * b) - 1 : round(j * b) + 2].max() for j in steps),
    )


def main():
    source, target = sys.argv[1:]
    raw = ffmpeg("-i", source, "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-").stdout
    x = np.frombuffer(raw, np.float32).reshape(-1, 2)
    mono = x.mean(1)
    # Ein Ausblenden am Ende zählt nicht mehr zum Stück.
    level = np.sqrt([np.mean(b**2) for b in np.array_split(mono, len(mono) // (RATE // 4))])
    loud = np.flatnonzero(level > 0.5 * np.median(level))[-1]
    end = (loud + 1) * (RATE // 4)

    features = onsets(mono[:end])
    beat = beat_length(features)
    window = 6 * RATE // HOP
    start = features[:window] - features[:window].mean(0)
    scores = {}
    for i in range(int(len(features) * 0.6), len(features) - window):
        # Nur volle vier Takte, sonst stolpert der Rhythmus.
        if abs((i / beat + 8) % 16 - 8) > 0.12:
            continue
        part = features[i : i + window]
        part = part - part.mean(0)
        scores[i] = (start * part).sum() / np.sqrt((start**2).sum() * (part**2).sum())
    best = max(scores.values())
    # Von den fast gleich guten Stellen die späteste, dann ist die Schleife am längsten.
    at = max(i for i, s in scores.items() if s > best - 0.03)
    at = max(range(at - 12, at + 13), key=lambda i: scores.get(i, -1))

    # Feinabgleich an der Wellenform, bis 5 ms in jede Richtung.
    head = mono[: 2 * RATE]
    shifts = range(-HOP, HOP + 1)
    loop = at * HOP + max(shifts, key=lambda d: head @ mono[at * HOP + d :][: len(head)])

    fade, tail = int(FADE * RATE), int(TAIL * RATE)
    t = np.linspace(0, np.pi / 2, fade)[:, None]
    blend = x[loop : loop + fade] * np.cos(t) ** 2 + x[:fade] * np.sin(t) ** 2
    out = np.concatenate([x[:loop], blend, x[fade : fade + tail]]).astype(np.float32)

    wav = ["-f", "f32le", "-ac", "2", "-ar", str(RATE), "-i", "-"]
    report = ffmpeg(*wav, "-af", "ebur128", "-f", "null", "-", data=out.tobytes()).stderr.decode()
    loudness = float(re.findall(r"I:\s+(-?[\d.]+) LUFS", report)[-1])
    out *= 10 ** ((LOUDNESS - loudness) / 20)
    ffmpeg(*wav, "-map_metadata", "-1", "-b:a", "128k", target, data=out.tobytes())
    print(
        f"{target}: Schleife {loop / RATE:.2f} s = {loop / HOP / beat:.2f} Schläge, Übereinstimmung {scores[at]:.2f}, "
        f"vorher {loudness:.1f} LUFS, Spitze {np.abs(out).max():.2f}"
    )


main()
