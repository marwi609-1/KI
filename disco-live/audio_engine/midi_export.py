"""Exportiert den aktuellen Loop als Standard-MIDI-Datei (mido)."""
from __future__ import annotations

import mido

from .engine import DiscoEngine
from .patterns import BARS, STEPS, bass_active, drum_hits

TPB = 480                    # Ticks pro Viertel
TICKS_STEP = TPB // 4        # Ticks pro 16tel
DRUM_NOTES = {"kick": 36, "clap": 39, "hat": 42, "ohat": 46}


def loop_to_midi(engine: DiscoEngine) -> mido.MidiFile:
    """Drei Spuren: Drums (Kanal 10), Bass, Lead – 4 Takte, im aktuellen Tempo."""
    mid = mido.MidiFile(ticks_per_beat=TPB)
    tracks = {name: mido.MidiTrack() for name in ("drums", "bass", "lead")}
    tracks["drums"].append(mido.MetaMessage("set_tempo", tempo=mido.bpm2tempo(engine.bpm), time=0))
    for name, t in tracks.items():
        t.name = name

    events = {name: [] for name in tracks}        # (tick, art, note, kanal, velocity)
    for g in range(STEPS * BARS):
        s, bar, tick = g % STEPS, g // STEPS, g * TICKS_STEP
        for hit in drum_hits(s, engine.intensity):
            n = DRUM_NOTES[hit]
            events["drums"] += [(tick, "note_on", n, 9, 100), (tick + TICKS_STEP // 2, "note_off", n, 9, 0)]
        if bass_active(s, engine.intensity):
            n = engine._bass_midi(bar)
            events["bass"] += [(tick, "note_on", n, 0, 100), (tick + int(TICKS_STEP * 1.8), "note_off", n, 0, 0)]
        deg = engine.melody[s]
        if deg is not None:
            n = engine.degree_to_midi(deg)
            events["lead"] += [(tick, "note_on", n, 1, 90), (tick + int(TICKS_STEP * 1.6), "note_off", n, 1, 0)]

    for name, track in tracks.items():
        last = 0
        for tick, kind, note, ch, vel in sorted(events[name], key=lambda e: (e[0], e[1] == "note_on")):
            track.append(mido.Message(kind, note=note, velocity=vel, channel=ch, time=tick - last))
            last = tick
        track.append(mido.MetaMessage("end_of_track", time=max(0, STEPS * BARS * TICKS_STEP - last)))
        mid.tracks.append(track)
    return mid
