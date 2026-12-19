"""Kern der Audio-Seite: Sequencer + Synths + Effekte + Analyse.

Die Engine ist vom Ausgabegerät entkoppelt: ``render(n)`` liefert einfach den nächsten
Block Stereo-Samples. Das macht sie testbar (ohne Soundkarte) und erlaubt später
andere Ausgaben (WAV, Browser-Stream).

Signalfluss::

    Drums ─────────────────────────────┐
    Bass ─┐                            ├─► Summe ─► Sättigung (tanh) ─► Ausgabe
    Lead ─┴► Resonanz-Tiefpass ─► Delay┘
              (Sidechain-Pump per Kick)

Thread-Sicherheit: Parameter sind einfache Zahlen/Listen, die der Steuer-Thread
setzt und der Audio-Thread liest. Das ist in CPython atomar genug für diese Demo.
"""
from __future__ import annotations

import math
from dataclasses import dataclass, field

import numpy as np
from scipy.signal import lfilter

from . import synth
from .patterns import BARS, DEFAULT_MELODY, PROGRESSION, STEPS, bass_active, drum_hits

SR = synth.SR
BLOCK = 512

# Tonleitern als Halbtonabstände vom Grundton
SCALES: dict[str, tuple[int, ...]] = {
    "minor": (0, 2, 3, 5, 7, 8, 10),
    "major": (0, 2, 4, 5, 7, 9, 11),
    "dorian": (0, 2, 3, 5, 7, 9, 10),
    "pentatonic": (0, 3, 5, 7, 10),
}
NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]

CUTOFF_MIN, CUTOFF_MAX = 120.0, 12000.0


@dataclass
class _Voice:
    buf: np.ndarray
    bus: str                      # "drums" | "bass" | "lead"
    pos: int = 0


@dataclass
class DiscoEngine:
    sr: int = SR
    bpm: float = 118.0
    cutoff: float = 2500.0        # Hz, Ziel-Grenzfrequenz des Filters
    resonance: float = 1.4        # Q
    intensity: float = 0.6        # 0..1: Dichte, Lautstärke, Sättigung
    delay_mix: float = 0.25
    bass_gain: float = 1.0        # Pegel der Basslinie, 0..2 (1 = Standard)
    scale_name: str = "minor"
    root_pc: int = 9              # Grundton als Pitch-Class (9 = A)
    melody: list = field(default_factory=lambda: list(DEFAULT_MELODY))  # Skalenstufen oder None

    def __post_init__(self) -> None:
        sr = self.sr
        self._kick, self._clap = synth.kick(sr), synth.clap(sr)
        self._hat, self._ohat = synth.hat(sr), synth.hat(sr, open_=True)
        self._voices: list[_Voice] = []
        self._to_next = 0                 # Samples bis zum nächsten Schritt
        self._step_len = 1                # Länge des aktuellen Schritts in Samples
        self.global_step = -1             # läuft endlos; Position im Loop = % (STEPS*BARS)
        self.beat_count = 0               # zählt Kicks → Visuals triggern darauf
        self.last_note = -1.0             # zuletzt gespielte Lead-Note (MIDI)
        self._cut_now = self.cutoff       # geglätteter Cutoff
        self._zi = np.zeros(2)
        self._duck = 1.0                  # Sidechain-Pegel
        self._delay_buf = np.zeros(2 * sr, dtype=np.float32)
        self._delay_w = 0
        self._scope = np.zeros(2048, dtype=np.float32)
        self._scope_w = 0

    # ------------------------------------------------------------------ Parameter
    def set_bpm(self, bpm: float) -> None:
        self.bpm = float(np.clip(bpm, 60, 180))

    def set_cutoff(self, hz: float) -> None:
        self.cutoff = float(np.clip(hz, CUTOFF_MIN, CUTOFF_MAX))

    def set_intensity(self, v: float) -> None:
        self.intensity = float(np.clip(v, 0.0, 1.0))

    def set_delay_mix(self, v: float) -> None:
        self.delay_mix = float(np.clip(v, 0.0, 0.9))

    def set_bass(self, v: float) -> None:
        self.bass_gain = float(np.clip(v, 0.0, 2.0))

    def set_scale(self, name: str | None = None, root_pc: int | None = None) -> None:
        if name is not None:
            if name not in SCALES:
                raise ValueError(f"Unbekannte Tonleiter: {name}")
            self.scale_name = name
        if root_pc is not None:
            self.root_pc = int(root_pc) % 12

    def set_melody(self, degrees: list) -> None:
        """Melodie als 16 Skalenstufen (int) oder None (Pause)."""
        if len(degrees) != STEPS:
            raise ValueError(f"Melodie braucht genau {STEPS} Einträge")
        self.melody = [None if d is None else int(d) for d in degrees]

    def clear_melody(self) -> None:
        self.melody = [None] * STEPS

    # ------------------------------------------------------------------ Tonleiter-Hilfen
    @property
    def _scale(self) -> tuple[int, ...]:
        return SCALES[self.scale_name]

    @property
    def tonic_ref(self) -> int:
        """Referenz-Grundton (MIDI) in der Nähe des Gesangsbereichs; A → 57 (A3)."""
        return 48 + self.root_pc

    def degree_to_midi(self, degree: int, octave_shift: int = 12) -> int:
        n = len(self._scale)
        return self.tonic_ref + octave_shift + 12 * (degree // n) + self._scale[degree % n]

    def midi_to_degree(self, midi: float) -> int:
        """Quantisiert eine (gesummte) MIDI-Note auf die nächste Skalenstufe (2 Oktaven)."""
        n = len(self._scale)
        m = float(midi)
        while m < self.tonic_ref - 3:
            m += 12
        while m > self.tonic_ref + 24:
            m -= 12
        return min(range(0, 2 * n), key=lambda d: abs(self.degree_to_midi(d, 0) - m))

    def _bass_midi(self, bar: int) -> int:
        n = len(self._scale)
        deg = PROGRESSION[bar % len(PROGRESSION)] % n
        m = self.tonic_ref - 24 + self._scale[deg]
        return m + 12 if m < 31 else m

    # ------------------------------------------------------------------ Live-Aufnahme
    def _step_float(self) -> float:
        """Aktuelle Position in Schritten inkl. Bruchteil (für Look-back beim Einsingen)."""
        frac = 1.0 - self._to_next / max(self._step_len, 1)
        return self.global_step + frac

    def record_degree(self, degree: int, lookback_s: float = 0.15) -> int:
        """Schreibt eine Skalenstufe an die Loop-Position von vor ``lookback_s`` Sekunden
        (gleicht die Erkennungslatenz des Summens aus). Gibt den Schritt zurück."""
        step_s = 60.0 / self.bpm / 4.0
        pos = self._step_float() - lookback_s / step_s
        idx = int(round(pos)) % STEPS
        self.melody[idx] = int(degree)
        return idx

    # ------------------------------------------------------------------ Sequencer
    def _trigger_step(self) -> None:
        self.global_step += 1
        s = self.global_step % STEPS
        bar = (self.global_step // STEPS) % BARS
        step_s = 60.0 / self.bpm / 4.0
        self._step_len = self._to_next = max(1, int(round(step_s * self.sr)))

        for name in drum_hits(s, self.intensity):
            buf = {"kick": self._kick, "clap": self._clap, "hat": self._hat, "ohat": self._ohat}[name]
            self._voices.append(_Voice(buf * (0.7 if name == "hat" and s % 2 == 1 else 1.0), "drums"))
            if name == "kick":
                self.beat_count += 1
                self._duck = 0.25                       # Sidechain: Synths ducken
        if bass_active(s, self.intensity):
            self._voices.append(_Voice(synth.bass_note(self._bass_midi(bar), step_s * 1.8, self.sr), "bass"))
        deg = self.melody[s]
        if deg is not None and self.intensity >= 0.05:
            m = self.degree_to_midi(deg)
            self.last_note = float(m)
            self._voices.append(_Voice(synth.lead_note(m, step_s * 1.6, self.sr), "lead"))
        if len(self._voices) > 48:                      # Sicherheitsnetz
            self._voices = self._voices[-48:]

    def _mix_voices(self, buses: dict, start: int, length: int) -> None:
        alive = []
        for v in self._voices:
            chunk = v.buf[v.pos:v.pos + length]
            buses[v.bus][start:start + len(chunk)] += chunk
            v.pos += length
            if v.pos < len(v.buf):
                alive.append(v)
        self._voices = alive

    # ------------------------------------------------------------------ Effekte
    def _lowpass(self, x: np.ndarray) -> np.ndarray:
        """RBJ-Biquad-Tiefpass; Cutoff wird pro Block exponentiell geglättet (klickfrei)."""
        self._cut_now *= (self.cutoff / self._cut_now) ** 0.25
        w0 = 2 * math.pi * min(self._cut_now, self.sr * 0.45) / self.sr
        alpha = math.sin(w0) / (2 * self.resonance)
        cw = math.cos(w0)
        b = np.array([(1 - cw) / 2, 1 - cw, (1 - cw) / 2])
        a = np.array([1 + alpha, -2 * cw, 1 - alpha])
        y, self._zi = lfilter(b / a[0], a / a[0], x, zi=self._zi)
        return y.astype(np.float32)

    def _delay(self, x: np.ndarray) -> np.ndarray:
        """Feedback-Delay (punktierte Achtel), nur für den Lead."""
        n, L = len(x), len(self._delay_buf)
        d = int(np.clip(3 * (60.0 / self.bpm / 4.0) * self.sr, n, L - 1))
        idx = (self._delay_w + np.arange(n)) % L
        wet = self._delay_buf[(idx - d) % L]
        self._delay_buf[idx] = x + wet * 0.45
        self._delay_w = (self._delay_w + n) % L
        return wet * self.delay_mix

    # ------------------------------------------------------------------ Render
    def render(self, n: int = BLOCK) -> np.ndarray:
        """Nächster Block, Form (n, 2), float32 in [-1, 1]."""
        buses = {k: np.zeros(n, dtype=np.float32) for k in ("drums", "bass", "lead")}
        pos = 0
        while pos < n:
            if self._to_next <= 0:
                self._trigger_step()
            chunk = min(n - pos, self._to_next)
            self._mix_voices(buses, pos, chunk)
            self._to_next -= chunk
            pos += chunk

        # Sidechain-Hüllkurve: pumpt zurück auf 1 (~0,2 s)
        duck = 1.0 - (1.0 - self._duck) * np.exp(-np.arange(n) / (0.12 * self.sr))
        self._duck = float(duck[-1])

        lead_gain = 0.35 + 0.65 * self.intensity
        synth_bus = self._lowpass(buses["bass"] * self.bass_gain + buses["lead"] * lead_gain)
        fx = self._delay(buses["lead"] * lead_gain)
        mix = buses["drums"] * 0.9 + (synth_bus + fx) * duck
        drive = 1.0 + 1.5 * self.intensity
        out = (np.tanh(mix * drive) / math.tanh(drive) * 0.8).astype(np.float32)

        # Mono-Mitschnitt fürs Spektrum
        k = len(self._scope)
        idx = (self._scope_w + np.arange(n)) % k
        self._scope[idx] = out
        self._scope_w = (self._scope_w + n) % k
        return np.repeat(out[:, None], 2, axis=1)

    # ------------------------------------------------------------------ Analyse für die Visuals
    def analysis(self, n_bands: int = 24) -> dict:
        """Spektrum (log-Bänder 0..1), Bass/Mitten/Höhen, RMS, Beat-Zähler, Position."""
        sig = np.roll(self._scope, -self._scope_w)
        win = np.hanning(len(sig))
        mag = np.abs(np.fft.rfft(sig * win)) / (win.sum() / 2)
        freqs = np.fft.rfftfreq(len(sig), 1.0 / self.sr)
        db = 20 * np.log10(mag + 1e-7)
        norm = np.clip((db + 90.0) / 70.0, 0.0, 1.0)

        edges = np.geomspace(40, 14000, n_bands + 1)
        bands = []
        for lo, hi in zip(edges[:-1], edges[1:]):
            sel = norm[(freqs >= lo) & (freqs < hi)]
            # Tiefe Bänder enthalten bei 2048er-FFT teils keinen Bin → interpolieren
            bands.append(float(sel.max()) if sel.size else float(np.interp(math.sqrt(lo * hi), freqs, norm)))

        def avg(lo: float, hi: float) -> float:
            sel = norm[(freqs >= lo) & (freqs < hi)]
            return float(sel.mean()) if sel.size else 0.0

        gs = self.global_step
        return {
            "bands": bands,
            "bass": avg(40, 160), "mid": avg(160, 2000), "high": avg(2000, 12000),
            "rms": float(np.sqrt(np.mean(sig ** 2))),
            "beat": self.beat_count,
            "step": gs % STEPS if gs >= 0 else 0,
            "bar": (gs // STEPS) % BARS if gs >= 0 else 0,
            "bpm": self.bpm,
            "intensity": self.intensity,
            "cutoff": float(math.log(self._cut_now / CUTOFF_MIN) / math.log(CUTOFF_MAX / CUTOFF_MIN)),
            "note": self.last_note,
        }

    def state(self) -> dict:
        """Langsam wechselnder Zustand für die Oberfläche (Melodie-Raster, Reglerwerte)."""
        return {
            "bpm": self.bpm, "cutoff_hz": self.cutoff, "intensity": self.intensity,
            "delay_mix": self.delay_mix, "bass": self.bass_gain,
            "scale": self.scale_name, "root": NOTE_NAMES[self.root_pc],
            "melody": [None if d is None else self.degree_to_midi(d) for d in self.melody],
            "melody_degrees": list(self.melody),
        }
