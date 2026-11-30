# Zeta Vortex

Deterministische Animation (~54 s) der Nullstellen der Riemannschen Zeta-Funktion:
Zahlengerade → Spiralbögen → konische Spirale → Kollaps → Ringe → Archimedische Spirale
→ galaktischer Wirbel → Starburst → finale Spirale mit gleißendem Kern.

Jeder Punkt entspricht einer Nullstelle 1/2 + iγₙ; die γₙ werden beim Start per
Riemann–Siegel-Formel berechnet (12 000 Nullstellen in < 1 s). Keine Zufallszahlen.

## Start
```bash
pip install numpy            # Pflicht; ffmpeg muss im PATH liegen (MP4)
python zeta_vortex.py                                   # -> zeta_vortex.mp4 (1280x720, 30 fps)
python zeta_vortex.py --res 1920x1080 --fps 60 --particles 30000 --out hq.mp4
python zeta_vortex.py --mode show --res 960x540         # live (pygame oder matplotlib)
python zeta_vortex.py --mode still --time 46.5          # Einzelbild als PNG
```
Optionen: `--duration`, `--lines`, `--exposure`, `--workers`, `--crf`.
Timeline und Formen: Methoden `ZetaScene._lines`, `._particles`, `._core` (Zeiten in Story-Sekunden 0–54).
