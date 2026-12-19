"""Muster-Logik, unabhängig vom Klang.

Wird sowohl vom Live-Sequencer als auch vom MIDI-Export benutzt, damit beide
exakt dasselbe spielen.
"""
from __future__ import annotations

STEPS = 16                      # 16tel-Schritte pro Takt
BARS = 4                        # Länge des Loops in Takten
PROGRESSION = (0, 5, 2, 6)      # Stufen der Akkordgrundtöne pro Takt (i – VI – III – VII)

# Start-Melodie als Skalenstufen (0 = Grundton, 7 = Oktave bei 7-stufiger Skala)
DEFAULT_MELODY: list[int | None] = [
    7, None, 9, None, 7, None, 4, None,
    5, None, 7, 9, None, 7, None, None,
]


def drum_hits(step: int, intensity: float) -> set[str]:
    """Welche Drum-Sounds fallen auf diesen 16tel-Schritt?

    Intensität steuert die Dichte: erst nur Kick, dann Clap, Hats, 16tel-Hats.
    """
    hits: set[str] = set()
    s = step % STEPS
    if intensity >= 0.05 and s % 4 == 0:
        hits.add("kick")                       # Four-on-the-floor
    if intensity >= 0.15 and s in (4, 12):
        hits.add("clap")
    if intensity >= 0.2 and s % 4 == 2:
        hits.add("ohat")                       # klassischer Offbeat-Open-Hat
    if intensity >= 0.45 and s % 2 == 0 and s % 4 != 2:
        hits.add("hat")                        # 8tel-Hats
    if intensity >= 0.7 and s % 2 == 1:
        hits.add("hat")                        # 16tel-Hats
    return hits


def bass_active(step: int, intensity: float) -> bool:
    """Bass: Downbeat plus Offbeats (Disco-typisch, rollt zwischen den Kicks), ab kleiner Intensität."""
    s = step % STEPS
    return intensity >= 0.1 and (s == 0 or s % 4 == 2 or (intensity >= 0.5 and s % 4 == 3))
