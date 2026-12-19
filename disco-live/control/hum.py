"""Summ-/Gesangs-Interpreter: rohe Pitch-Frames → Musik-Befehle.

Der Browser schickt ~30× pro Sekunde ``{"f0": Hz oder 0, "level": 0..1}``.
Diese Klasse entscheidet daraus, *was das Summen bewirkt* (Mapping steht unten und
lässt sich per ``set_hum_mapping`` ein-/ausschalten):

* **Noten-Onset** (Ton ≥ ~130 ms stabil) → in die Loop-Melodie einsingen (Looper-Prinzip:
  die Note landet auf dem Schritt, an dem sie gesungen wurde, quantisiert auf die Tonleiter)
* **Lautstärke** → Intensität (geglättet)
* **Tonhöhe** (relativ in 2 Oktaven um die Grundtonlage) → Filter-Cutoff
"""
from __future__ import annotations

import math

from .commands import Controller, _hz_to_norm

STABLE_FRAMES = 4          # so viele gleiche Notenkandidaten in Folge = Onset (~130 ms bei 30 Hz)
MIN_LEVEL = 0.05           # darunter gilt es als Stille


class HumInterpreter:
    def __init__(self, controller: Controller) -> None:
        self.ctl = controller
        self._cand: int | None = None
        self._count = 0
        self._last_emitted: int | None = None
        self._intensity = None            # geglätteter Wert
        self._cut_norm = None
        self.voiced = False

    @staticmethod
    def hz_to_midi(f0: float) -> float:
        return 69.0 + 12.0 * math.log2(f0 / 440.0)

    def feed(self, f0: float, level: float) -> None:
        eng, m = self.ctl.engine, self.ctl.hum_mapping
        voiced = f0 > 60 and level >= MIN_LEVEL
        self.voiced = voiced
        if not voiced:
            self._cand, self._count, self._last_emitted = None, 0, None
            return

        midi = self.hz_to_midi(f0)

        # Lautstärke → Intensität (0.25 … 1.0), leicht geglättet
        if m["intensity"]:
            target = min(1.0, 0.25 + level * 1.2)
            self._intensity = target if self._intensity is None else self._intensity + 0.2 * (target - self._intensity)
            eng.set_intensity(self._intensity)

        # Tonhöhe → Filter: tiefe Lage dumpf, hohe Lage offen (≈ 2 Oktaven um A3)
        if m["filter"]:
            t = min(1.0, max(0.0, (midi - 45.0) / 24.0))
            self._cut_norm = t if self._cut_norm is None else self._cut_norm + 0.25 * (t - self._cut_norm)
            eng.set_cutoff(120.0 * (12000.0 / 120.0) ** (0.15 + 0.8 * self._cut_norm))

        # Noten-Onset → Melodie aufnehmen
        if m["record"]:
            cand = round(midi)
            if cand == self._cand:
                self._count += 1
            else:
                self._cand, self._count = cand, 1
            if self._count >= STABLE_FRAMES and cand != self._last_emitted:
                self._last_emitted = cand
                self.ctl.execute({"cmd": "record_note", "midi": cand})
