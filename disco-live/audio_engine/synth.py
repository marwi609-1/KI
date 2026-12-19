"""Einfache Klangerzeuger: vorab gerenderte Einzelschüsse (numpy)."""
from __future__ import annotations

import numpy as np

SR = 44100
_rng = np.random.default_rng(7)


def midi_to_hz(m: float) -> float:
    return 440.0 * 2.0 ** ((m - 69.0) / 12.0)


def kick(sr: int = SR) -> np.ndarray:
    """Sinus mit schnell fallender Tonhöhe + Exp-Decay."""
    t = np.arange(int(0.38 * sr)) / sr
    freq = 45.0 + 110.0 * np.exp(-t * 28.0)
    phase = 2 * np.pi * np.cumsum(freq) / sr
    env = np.exp(-t * 9.0)
    click = np.exp(-t * 400.0) * 0.4
    return (np.sin(phase) * env + click).astype(np.float32) * 0.95


def _highpassed_noise(n: int) -> np.ndarray:
    x = _rng.standard_normal(n).astype(np.float32)
    return np.diff(x, prepend=0.0)             # 1. Differenz = grober Hochpass


def hat(sr: int = SR, open_: bool = False) -> np.ndarray:
    dur, decay = (0.28, 16.0) if open_ else (0.06, 70.0)
    t = np.arange(int(dur * sr)) / sr
    return (_highpassed_noise(len(t)) * np.exp(-t * decay) * 0.22).astype(np.float32)


def clap(sr: int = SR) -> np.ndarray:
    """Drei kurze Rauschbursts + Nachhall-Schwanz."""
    t = np.arange(int(0.22 * sr)) / sr
    env = np.zeros_like(t)
    for off in (0.0, 0.012, 0.024):
        m = t >= off
        env[m] += np.exp(-(t[m] - off) * 160.0)
    env += 0.5 * np.exp(-t * 22.0) * (t > 0.03)
    return (_highpassed_noise(len(t)) * env * 0.28).astype(np.float32)


def _adsr(n: int, sr: int, a: float, decay: float, sustain: float, r: float) -> np.ndarray:
    t = np.arange(n) / sr
    env = np.minimum(t / max(a, 1e-4), 1.0) * (sustain + (1 - sustain) * np.exp(-t * decay))
    rel = int(r * sr)
    if rel > 0 and rel < n:
        env[-rel:] *= np.linspace(1.0, 0.0, rel)
    return env


def lead_note(midi: float, dur: float, sr: int = SR) -> np.ndarray:
    """Zwei leicht verstimmte Sägezähne + Rechteck — klassischer Disco-Lead."""
    n = int(dur * sr)
    t = np.arange(n) / sr
    f = midi_to_hz(midi)
    saw = lambda fr: 2.0 * ((fr * t) % 1.0) - 1.0
    sig = 0.5 * saw(f * 0.997) + 0.5 * saw(f * 1.003) + 0.25 * np.sign(np.sin(2 * np.pi * f * t))
    return (sig * _adsr(n, sr, 0.004, 3.0, 0.45, 0.04) * 0.30).astype(np.float32)


def bass_note(midi: float, dur: float, sr: int = SR) -> np.ndarray:
    """Sub-Sinus + Säge, kurz und knackig."""
    n = int(dur * sr)
    t = np.arange(n) / sr
    f = midi_to_hz(midi)
    sig = np.sin(2 * np.pi * f * t) * 0.7 + (2.0 * ((f * t) % 1.0) - 1.0) * 0.35
    return (sig * _adsr(n, sr, 0.003, 5.0, 0.35, 0.02) * 0.55).astype(np.float32)
