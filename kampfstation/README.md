# Kampfstation

Kamerafahrt (165 s) um eine frei entworfene Kampfstation, gerendert mit einer eigenen Engine `ksr` (C++20, Vulkan Compute, derselbe SDF-Raymarching-Kernel auf CPU und iGPU). Ton, Musik und Werkzeuge sind in Python geschrieben.

## Abgaben

| Ordner | Inhalt |
|---|---|
| `checkpoints/cp1/` | Checkpoint 1 (Previz): Stills; Videos `cp1_previz*.mp4` nur lokal (nicht versioniert) |
| `checkpoints/cp2/` | Checkpoint 2 (abgenommen): Stills; Videos `cp2*.mp4` nur lokal (nicht versioniert) |

## Aufbau

| Pfad | Zweck |
|---|---|
| `engine/` | Render-Engine `ksr` (CMake, Shader in `engine/shaders/`) |
| `scene/shot.txt` | Kamerapfad, Timing, Ereignisse, Schiffe – änderbar ohne Neubau |
| `scripts/render_cp1.sh`, `scripts/render_cp2.sh` | Checkpoint mit einem Befehl rendern (Build → Frames → Ton → Encode → Stills) |
| `scripts/sound.py`, `scripts/audio.py` | Ton für CP2 bzw. CP1 |
| `scripts/pathedit.py` | Kamerapfad-Editor im Browser (`http://127.0.0.1:8765`) |
| `AUFTRAG.md` | ursprünglicher Auftrag |
| `NOTES.md` | Entwurf, Engine-Entscheidungen, Messungen (CP1) |
| `PROGRESS.md` | Arbeitsstand CP2, Messwerte, Hinweise zur Wiederaufnahme |
| `build/`, `build-dev/`, `work/`, `.venv/` | lokal, nicht versioniert |

## Bauen und rendern

Voraussetzungen: [uv](https://docs.astral.sh/uv/), Vulkan-SDK/-Treiber, C++20-Compiler. CMake und Ninja kommen über `uv`.

```bash
cd kampfstation
nice -n 10 uv run cmake -S engine -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
nice -n 10 uv run cmake --build build -j 10

scripts/render_cp2.sh      # ~3 h auf der iGPU; BACKEND=cpu für reinen CPU-Lauf
```

Kamerapfad prüfen ohne Oberfläche: `./build/ksr pathcheck --out /tmp/p.csv`.
