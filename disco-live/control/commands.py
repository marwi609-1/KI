"""Befehlsschema + Ausführung.

Alles, was die Musik verändert (Text, Stimme, Gemini-Tool-Call, Slider in der UI),
läuft als kleines JSON-Objekt durch :meth:`Controller.execute`::

    {"cmd": "set_tempo", "bpm": 128}
    {"cmd": "set_filter", "value": 0.3}          # 0 = dunkel … 1 = offen
    {"cmd": "set_intensity", "value": 0.9}
    {"cmd": "set_melody", "degrees": [7, null, 9, ...]}   # 16 Skalenstufen
    {"cmd": "set_scale", "name": "major", "root": "C"}

``TOOL_DECLARATIONS`` beschreibt dieselben Befehle als Function-Calling-Schema
(JSON-Schema-Stil, wie es Gemini Live & Co. erwarten) – ein Sprachmodell kann sie
direkt als Tools aufrufen, ohne dass sich an der Engine etwas ändert.
"""
from __future__ import annotations

import math
from dataclasses import dataclass
from typing import Callable

from audio_engine import DiscoEngine, SCALES
from audio_engine.engine import CUTOFF_MAX, CUTOFF_MIN, NOTE_NAMES

from .text_parser import parse_text


@dataclass
class Result:
    ok: bool
    message: str

    def to_dict(self) -> dict:
        return {"ok": self.ok, "message": self.message}


def _norm_to_hz(v: float) -> float:
    """0..1 → Cutoff in Hz (logarithmisch, entspricht dem Hörempfinden)."""
    v = min(max(float(v), 0.0), 1.0)
    return CUTOFF_MIN * (CUTOFF_MAX / CUTOFF_MIN) ** v


def _hz_to_norm(hz: float) -> float:
    return math.log(hz / CUTOFF_MIN) / math.log(CUTOFF_MAX / CUTOFF_MIN)


class Controller:
    """Übersetzt Befehle in Engine-Aufrufe. Keine Audio-Logik hier drin."""

    def __init__(self, engine: DiscoEngine, on_event: Callable[[str], None] | None = None) -> None:
        self.engine = engine
        self.on_event = on_event or (lambda msg: None)
        self.hum_mapping = {"record": True, "intensity": True, "filter": True}
        self._handlers: dict[str, Callable[[dict], str]] = {
            "set_tempo": self._set_tempo,
            "adjust_tempo": self._adjust_tempo,
            "set_filter": self._set_filter,
            "adjust_filter": self._adjust_filter,
            "set_intensity": self._set_intensity,
            "adjust_intensity": self._adjust_intensity,
            "set_delay": self._set_delay,
            "set_bass": self._set_bass,
            "adjust_bass": self._adjust_bass,
            "set_melody": self._set_melody,
            "clear_melody": self._clear_melody,
            "record_note": self._record_note,
            "set_scale": self._set_scale,
            "set_hum_mapping": self._set_hum_mapping,
        }

    # ---- Eingänge -------------------------------------------------------------
    def execute(self, command: dict) -> Result:
        name = command.get("cmd")
        handler = self._handlers.get(name)
        if handler is None:
            return Result(False, f"Unbekannter Befehl: {name!r}")
        try:
            msg = handler(command)
        except (KeyError, TypeError, ValueError) as exc:
            return Result(False, f"{name}: ungültige Argumente ({exc})")
        self.on_event(msg)
        return Result(True, msg)

    def handle_text(self, text: str) -> list[Result]:
        """Freitext (z. B. Transkript von Voice Mode) → Befehle → ausführen."""
        commands = parse_text(text)
        if not commands:
            return [Result(False, f"Nicht verstanden: {text!r}")]
        return [self.execute(c) for c in commands]

    def handle_tool_call(self, name: str, args: dict | None = None) -> dict:
        """Einstieg für Function-Calling (Gemini Live): gibt ein JSON-Ergebnis zurück."""
        return self.execute({"cmd": name, **(args or {})}).to_dict()

    # ---- Handler --------------------------------------------------------------
    def _set_tempo(self, c: dict) -> str:
        self.engine.set_bpm(float(c["bpm"]))
        return f"Tempo → {self.engine.bpm:.0f} BPM"

    def _adjust_tempo(self, c: dict) -> str:
        self.engine.set_bpm(self.engine.bpm + float(c["delta"]))
        return f"Tempo → {self.engine.bpm:.0f} BPM"

    def _set_filter(self, c: dict) -> str:
        self.engine.set_cutoff(_norm_to_hz(c["value"]))
        return f"Filter → {self.engine.cutoff:.0f} Hz"

    def _adjust_filter(self, c: dict) -> str:
        v = _hz_to_norm(self.engine.cutoff) + float(c["delta"])
        self.engine.set_cutoff(_norm_to_hz(v))
        return f"Filter → {self.engine.cutoff:.0f} Hz"

    def _set_intensity(self, c: dict) -> str:
        self.engine.set_intensity(float(c["value"]))
        return f"Intensität → {self.engine.intensity:.2f}"

    def _adjust_intensity(self, c: dict) -> str:
        self.engine.set_intensity(self.engine.intensity + float(c["delta"]))
        return f"Intensität → {self.engine.intensity:.2f}"

    def _set_delay(self, c: dict) -> str:
        self.engine.set_delay_mix(float(c["value"]))
        return f"Delay → {self.engine.delay_mix:.2f}"

    def _set_bass(self, c: dict) -> str:
        self.engine.set_bass(float(c["value"]))
        return f"Bass → {self.engine.bass_gain:.2f}"

    def _adjust_bass(self, c: dict) -> str:
        self.engine.set_bass(self.engine.bass_gain + float(c["delta"]))
        return f"Bass → {self.engine.bass_gain:.2f}"

    def _set_melody(self, c: dict) -> str:
        self.engine.set_melody(list(c["degrees"]))
        return "Melodie gesetzt"

    def _clear_melody(self, c: dict) -> str:
        self.engine.clear_melody()
        return "Melodie gelöscht – summ eine neue ein"

    def _record_note(self, c: dict) -> str:
        """Eine (gesummte/gesungene) MIDI-Note quantisieren und in den Loop schreiben."""
        deg = self.engine.midi_to_degree(float(c["midi"]))
        step = self.engine.record_degree(deg, float(c.get("lookback_s", 0.15)))
        return f"Note {NOTE_NAMES[self.engine.degree_to_midi(deg) % 12]} → Schritt {step + 1}"

    def _set_scale(self, c: dict) -> str:
        root = c.get("root")
        pc = None
        if root is not None:
            r = str(root).upper().replace("♯", "#")
            if r not in NOTE_NAMES:
                raise ValueError(f"Unbekannter Grundton {root!r}")
            pc = NOTE_NAMES.index(r)
        self.engine.set_scale(c.get("name"), pc)
        return f"Tonleiter → {NOTE_NAMES[self.engine.root_pc]} {self.engine.scale_name}"

    def _set_hum_mapping(self, c: dict) -> str:
        for key in self.hum_mapping:
            if key in c:
                self.hum_mapping[key] = bool(c[key])
        on = [k for k, v in self.hum_mapping.items() if v]
        return "Summen steuert: " + (", ".join(on) if on else "nichts")


# ---- Function-Calling-Schema (z. B. für Gemini Live) -----------------------------------
def _fn(name: str, desc: str, props: dict, required: list[str] | None = None) -> dict:
    return {"name": name, "description": desc,
            "parameters": {"type": "object", "properties": props, "required": required or list(props)}}


_NUM = lambda d: {"type": "number", "description": d}

TOOL_DECLARATIONS: list[dict] = [
    _fn("set_tempo", "Setzt das Tempo in BPM (60–180).", {"bpm": _NUM("Beats pro Minute")}),
    _fn("adjust_tempo", "Ändert das Tempo relativ.", {"delta": _NUM("BPM-Änderung, z. B. +8 oder -10")}),
    _fn("set_filter", "Filter-Helligkeit: 0 = dunkel/dumpf, 1 = offen/hell.", {"value": _NUM("0..1")}),
    _fn("adjust_filter", "Filter relativ öffnen (+) oder schließen (-).", {"delta": _NUM("z. B. +0.2")}),
    _fn("set_intensity", "Energie/Dichte von Musik und Visuals, 0 = Breakdown, 1 = Peak.", {"value": _NUM("0..1")}),
    _fn("adjust_intensity", "Intensität relativ ändern.", {"delta": _NUM("z. B. +0.2")}),
    _fn("set_delay", "Delay-Anteil auf der Melodie.", {"value": _NUM("0..0.9")}),
    _fn("set_bass", "Pegel der Basslinie: 0 = aus, 1 = Standard, 2 = maximal.", {"value": _NUM("0..2")}),
    _fn("adjust_bass", "Bass relativ lauter (+) oder leiser (-) machen.", {"delta": _NUM("z. B. +0.4")}),
    _fn("set_melody", "Setzt die 16-Schritt-Melodie als Skalenstufen (null = Pause).",
        {"degrees": {"type": "array", "items": {"type": ["integer", "null"]}, "minItems": 16, "maxItems": 16}}),
    _fn("clear_melody", "Löscht die Melodie (danach neu einsingen).", {}),
    _fn("set_scale", "Tonleiter und/oder Grundton wählen.",
        {"name": {"type": "string", "enum": list(SCALES)}, "root": {"type": "string", "description": "z. B. A, C#, F"}},
        required=[]),
    _fn("set_hum_mapping", "Was das Summen steuert (Melodie aufnehmen, Intensität, Filter).",
        {"record": {"type": "boolean"}, "intensity": {"type": "boolean"}, "filter": {"type": "boolean"}}, required=[]),
]
