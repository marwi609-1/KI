"""Macht aus den Tönen von ElevenLabs die Dateien für das Spiel.

Schneidet die Stille vor dem Aufschlag weg, damit der Ton ohne Verzug kommt, und bringt alle auf
eine Lautstärke. Der Wald wird eine Schleife wie die Musik: Das Spiel wiederholt von `FADE`
Sekunden nach dem Anfang bis `TAIL` Sekunden vor dem Ende (`crates/game/src/sound.rs`).

Aufruf aus mtb3d/:
uv run --with numpy --with imageio-ffmpeg tools/sounds/bake_sounds.py quellen/toene content/sounds
"""

import subprocess
import sys
from pathlib import Path

import imageio_ffmpeg
import numpy as np

RATE = 48_000
FADE, TAIL = 2.0, 0.5
# Mittlerer Pegel der lautesten 50 ms, beim Wald des ganzen Stücks.
LOUD, FOREST = 0.2, 0.03
PEAK = 0.89

# Von Marco am 27.12.2026 ausgewählt.
SINGLE = {
    "landing_soft": "weich-3",
    "landing_medium": "mittel-4",
    "crash_tumble": "sturz-a-2",
    "crash_slide": "sturz-b-1",
}


def ffmpeg(*args, data=None):
    command = [imageio_ffmpeg.get_ffmpeg_exe(), "-v", "error", "-y", *args]
    return subprocess.run(command, input=data, capture_output=True, check=True).stdout


def level(x, window=480):
    mono = x.mean(1)
    count = len(mono) // window
    return np.sqrt(np.mean(mono[: count * window].reshape(-1, window) ** 2, 1)) + 1e-7


def cut(x, onset=12):
    """Vom Aufschlag bis zum Ausklang. Es beginnt, wo der Ton `onset` dB unter der Spitze liegt."""
    db = 20 * np.log10(level(x))
    start = max(0, np.argmax(db > db.max() - onset) * 480 - 480)
    end = (np.flatnonzero(db > db.max() - 42)[-1] + 1) * 480
    x = x[start:end].copy()
    rise, fall = min(240, len(x)), min(RATE // 12, len(x))
    x[:rise] *= np.linspace(0, 1, rise)[:, None]
    x[-fall:] *= np.linspace(1, 0, fall)[:, None]
    return x


def loudness(x, target):
    return x * min(target / level(x, 2400).max(), PEAK / np.abs(x).max())


def main():
    source, target = map(Path, sys.argv[1:])
    target.mkdir(parents=True, exist_ok=True)

    def load(name):
        raw = ffmpeg("-i", str(source / f"{name}.mp3"), "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-")
        return np.frombuffer(raw, np.float32).reshape(-1, 2)

    def save(name, x, rate):
        wav = ["-f", "f32le", "-ac", "2", "-ar", str(RATE), "-i", "-"]
        file = target / f"{name}.mp3"
        ffmpeg(*wav, "-map_metadata", "-1", "-b:a", rate, str(file), data=x.astype(np.float32).tobytes())
        print(f"{file}: {len(x) / RATE:.2f} s, Spitze {np.abs(x).max():.2f}, {file.stat().st_size / 1000:.0f} kB")

    for name, take in SINGLE.items():
        save(name, loudness(cut(load(take)), LOUD), "192k")

    # Der harten Landung fehlt der Bass, den bringt der Aufschlag der mittleren mit.
    rattle = loudness(cut(load("hart-2")), 0.13)
    thud = loudness(cut(load("mittel-4")), LOUD)
    hard = np.zeros((max(len(rattle), len(thud)), 2))
    hard[: len(rattle)] += rattle
    hard[: len(thud)] += thud
    save("landing_hard", loudness(hard, 0.24), "192k")

    # Zuschauer: Einer schwillt beim Heranfahren an, ab der Ziellinie jubeln die übrigen gestaffelt.
    save("cheer_near", loudness(cut(load("jubel-4"), 24), LOUD), "128k")
    parts = [(0.0, "jubel-1", 12), (0.8, "jubel-2", 18), (2.6, "jubel-3", 18)]
    parts = [(int(at * RATE), loudness(cut(load(take), onset), LOUD)) for at, take, onset in parts]
    crowd = np.zeros((max(at + len(x) for at, x in parts), 2))
    for at, x in parts:
        crowd[at : at + len(x)] += x
    save("cheer_finish", loudness(crowd, LOUD), "128k")

    # Schon als Schleife erzeugt. Anlauf und Reserve fangen die Pausen ab, die MP3 an den Enden lässt.
    x = load("wald-2")
    x = x * (FOREST / np.sqrt(np.mean(x**2)))
    save("forest", np.concatenate([x[-int(FADE * RATE) :], x, x[: int(TAIL * RATE)]]), "128k")


main()
