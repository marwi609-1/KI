"""Ton für Checkpoint 2, vollständig synthetisiert (keine Samples, keine Zitate).

Eingaben (aus ksr):
  CAM.csv    ksr camdump   – Kamera pro Frame, Brücken, Grabenlage
  SHIPS.csv  ksr shipdump  – jedes hörbare Schiff pro Frame
  shot.txt                 – Events (charge, converge, fire, impact, breakup)

Drei Busse:
  Musik  – eigene Komposition in d-Moll (Motiv D–C–F–E–B–A, Tritonus-Fall),
           Streicher, Hörner, Chor (Formanten), Ostinato 3+3+2, Trommeln, Glocken;
           Akzente auf Grabeneinfahrt und Nahvorbeiflüge, Stille beim Feuern
  Foley  – jedes Schiff einzeln (Klang je Klasse, Doppler, Entfernung, Richtung),
           jede Brücke einzeln (Anflug, Wumms, Metallresonanz), Ereignisse
  Raum   – Wind zur näheren Grabenwand, Hall: im Graben kurz/metallisch,
           draußen lang/dunkel; Musik weicht unter großen Effekten zurück

Nutzung:
  uv run python scripts/sound.py CAM.csv SHIPS.csv scene/shot.txt OUT.wav [STEMDIR]
"""

import collections
import csv
import sys
import wave

import numpy as np

SR = 48000
rng = np.random.default_rng(11)


# ------------------------------------------------------------------ helpers
def load_events(path):
    ev, dur = {}, 165.0
    for line in open(path, encoding="utf-8"):
        f = line.split("#")[0].split()
        if not f:
            continue
        if f[0] == "event":
            ev[f[1]] = float(f[2])
        elif f[0] == "duration":
            dur = float(f[1])
    return ev, dur


def fft_filter(x, H_fn):
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / SR)
    return np.fft.irfft(X * H_fn(np.maximum(f, 1e-3)), len(x))


def lp(x, fc, order=2):
    return fft_filter(x, lambda f: 1 / np.sqrt(1 + (f / fc) ** (2 * order)))


def hp(x, fc, order=2):
    return fft_filter(x, lambda f: 1 / np.sqrt(1 + (fc / f) ** (2 * order)))


def bp(x, lo, hi):
    return fft_filter(x, lambda f: 1 / np.sqrt(1 + (f / hi) ** 4) / np.sqrt(1 + (lo / f) ** 4))


def convolve(x, ir):
    n = len(x) + len(ir) - 1
    nfft = 1 << (n - 1).bit_length()
    y = np.fft.irfft(np.fft.rfft(x, nfft) * np.fft.rfft(ir, nfft), nfft)
    return y[: len(x)]


def smooth(x, k):
    if k <= 1:
        return x
    return np.convolve(np.pad(x, k, mode="edge"), np.ones(2 * k + 1) / (2 * k + 1), mode="valid")


def pan_gains(p):
    """Konstante Leistung, p in [-1, 1] (+ = rechts)."""
    a = (np.clip(p, -1, 1) + 1) * np.pi / 4
    return np.cos(a), np.sin(a)


def add(bus, i0, sig, gl, gr=None):
    """Mischt sig ab Sample i0 in den Stereo-Bus (gl/gr Skalar oder Array)."""
    if gr is None:
        gr = gl
    n = len(bus)
    a, b = max(i0, 0), min(i0 + len(sig), n)
    if b <= a:
        return
    s = sig[a - i0 : b - i0]
    gl = gl[a - i0 : b - i0] if np.ndim(gl) else gl
    gr = gr[a - i0 : b - i0] if np.ndim(gr) else gr
    bus[a:b, 0] += s * gl
    bus[a:b, 1] += s * gr


def write_wav(path, x):
    pcm = (np.clip(x, -1, 1) * 32767).astype(np.int16)
    with wave.open(path, "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(pcm.tobytes())


def hall_ir(seconds, t60_low, t60_high, predelay, early, seed):
    """Synthetische Stereo-Impulsantwort: frühe Reflexionen + frequenzabhängiger Nachhall."""
    r = np.random.default_rng(seed)
    n = int(seconds * SR)
    t = np.arange(n) / SR
    out = np.zeros((n, 2))
    for c in range(2):
        noise = r.standard_normal(n)
        lo = lp(noise, 700) * 10 ** (-3 * t / t60_low)
        hi = hp(noise, 700) * 10 ** (-3 * t / t60_high)
        tail = (lo + hi) * np.clip((t - predelay) / 0.02, 0, 1)
        for d, g in early:
            k = int((d + 0.0013 * c * (1 if g > 0 else -1)) * SR)
            if k < n:
                tail[k] += abs(g) * 4.0
        out[:, c] = tail
    return out / np.sqrt(np.sum(out**2) / 2)


# ------------------------------------------------------------------ music
NOTE = {"C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6,
        "G": 7, "G#": 8, "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11}


def hz(name):
    p, o = name[:-1], int(name[-1])
    midi = 12 * (o + 1) + NOTE[p]
    return 440.0 * 2 ** ((midi - 69) / 12)


def adsr(n, att, rel, total_sustain):
    """Weicher Einsatz (1-cos), Halten, exponentielles Ausklingen."""
    t = np.arange(n) / SR
    e = np.where(t < att, 0.5 - 0.5 * np.cos(np.pi * np.clip(t / max(att, 1e-4), 0, 1)), 1.0)
    rel_t = np.clip(t - total_sustain, 0, None)
    e *= np.exp(-rel_t / max(rel / 4.0, 1e-3)) * (t < total_sustain + rel)
    return e


def additive(f_t, n, amp_fn, kmax, fmax=9000.0, phase0=None):
    """Summe von Harmonischen; f_t Frequenz pro Sample, amp_fn(k) -> Skalar oder Array."""
    ph = 2 * np.pi * np.cumsum(f_t) / SR
    sig = np.zeros(n)
    fm = float(np.max(f_t))
    for k in range(1, kmax + 1):
        if k * fm > fmax:
            break
        p0 = phase0[k % len(phase0)] if phase0 is not None else rng.uniform(0, 2 * np.pi)
        sig += amp_fn(k) * np.sin(k * ph + p0)
    return sig


def strings(bus, notes, t0, t1, gain, att=1.8, rel=2.5, bright=5.0, spread=0.6, trem=None):
    dur = t1 - t0
    n = int((dur + rel) * SR)
    t = np.arange(n) / SR
    env = adsr(n, att, rel, dur)
    for j, name in enumerate(notes):
        f0 = hz(name) if isinstance(name, str) else name
        for v, cents in enumerate((-6.0, 0.0, 7.0)):
            vib = 1 + 0.0022 * np.sin(2 * np.pi * (5.1 + 0.3 * v) * t + j + v) * np.clip(t / 1.2, 0, 1)
            f = f0 * 2 ** (cents / 1200) * vib
            sig = additive(f, n, lambda k: (1.0 / k) * np.exp(-(k - 1) / bright), 18)
            if trem is not None:
                sig *= trem[:n] if len(trem) >= n else np.pad(trem, (0, n - len(trem)), mode="edge")
            p = spread * ((v - 1) * 0.6 + (j / max(len(notes) - 1, 1) - 0.5) * 0.8)
            gl, gr = pan_gains(p)
            add(bus, int(t0 * SR), sig * env * gain / np.sqrt(len(notes) * 3), gl, gr)


def horn(bus, t0, dur, name, vel, gain, pan=0.0):
    horn_freq(bus, t0, dur, hz(name), vel, gain, pan)


FORMANTS_AH = ((750, 1.0, 260), (1150, 0.5, 320), (2700, 0.07, 600))


def choir(bus, notes, t0, t1, gain, att=2.2, rel=3.0):
    dur = t1 - t0
    n = int((dur + rel) * SR)
    t = np.arange(n) / SR
    env = adsr(n, att, rel, dur)
    for j, name in enumerate(notes):
        f0 = hz(name)
        for v in range(4):
            det = 2 ** (rng.uniform(-9, 9) / 1200)
            f = f0 * det * (1 + 0.004 * np.sin(2 * np.pi * rng.uniform(4.8, 6.0) * t + rng.uniform(0, 6)))

            def amp(k, f0=f0):
                fk = k * f0
                return sum(a * np.exp(-(((fk - F) / bw) ** 2)) for F, a, bw in FORMANTS_AH) + 0.02 / k
            sig = additive(f, n, amp, 40, fmax=4500)
            gl, gr = pan_gains((v / 3 - 0.5) * 1.2)
            add(bus, int(t0 * SR), sig * env * gain / np.sqrt(len(notes) * 4), gl, gr)


def pluck(bus, t0, name, vel, gain, dur=0.2):
    f0 = hz(name) if isinstance(name, str) else name
    n = int((dur + 0.25) * SR)
    t = np.arange(n) / SR
    b = 1.0 + 6.0 * vel * np.exp(-t / 0.06)
    env = np.clip(t / 0.004, 0, 1) * np.exp(-t / (0.09 + 0.1 * dur)) * np.clip((dur + 0.25 - t) / 0.05, 0, 1)
    sig = additive(np.full(n, f0), n, lambda k: (1.0 / k) * np.exp(-(k - 1) / b), 14, fmax=6000)
    sig2 = additive(np.full(n, f0 * 1.004), n, lambda k: (1.0 / k) * np.exp(-(k - 1) / b), 14, fmax=6000)
    add(bus, int(t0 * SR), sig * env * gain * vel, 0.8, 0.6)
    add(bus, int(t0 * SR), sig2 * env * gain * vel, 0.6, 0.8)


def drum(bus, t0, f0, vel, gain, decay=0.7, pan=0.0):
    n = int((decay * 5 + 0.1) * SR)
    t = np.arange(n) / SR
    f = f0 * (1 + 1.4 * np.exp(-t / 0.025))
    body = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / decay)
    thump = lp(rng.standard_normal(n), 220) * np.exp(-t / 0.09) * 2.5
    click = bp(rng.standard_normal(n), 800, 5000) * np.exp(-t / 0.008) * 0.6
    sig = (body + thump + click) * vel * gain
    gl, gr = pan_gains(pan)
    add(bus, int(t0 * SR), sig, gl, gr)


def bell(bus, t0, name, vel, gain, pan=0.0):
    f0 = hz(name)
    n = int(4.5 * SR)
    t = np.arange(n) / SR
    sig = np.zeros(n)
    for r, a, d in ((1.0, 1.0, 3.5), (2.0, 0.35, 2.2), (2.76, 0.5, 1.6), (4.07, 0.22, 1.0), (5.4, 0.15, 0.7)):
        sig += a * np.sin(2 * np.pi * f0 * r * t + rng.uniform(0, 6)) * np.exp(-t / d)
    sig *= np.clip(t / 0.002, 0, 1)
    gl, gr = pan_gains(pan)
    add(bus, int(t0 * SR), sig * vel * gain, gl, gr)


# The motif (own): D–C–F–E–Bb–A, rhythm long-short-long, falling tritone E->Bb.
MOTIF = (("D", 1.5), ("C", 0.5), ("F", 2.0), ("E", 1.0), ("Bb", 1.0), ("A", 3.0))


def motif_notes(octave_shift=0, transpose=0):
    out = []
    for p, d in MOTIF:
        o = 4 if p in ("D", "C", "F", "E") else 3
        midi = 12 * (o + 1 + octave_shift) + NOTE[p] + transpose
        out.append((440.0 * 2 ** ((midi - 69) / 12), d))
    return out


def horn_freq(bus, t0, dur, f0, vel, gain, pan=0.0):
    """Hornsatz (zwei leicht verstimmte Stimmen), Helligkeit schwillt mit dem Einsatz."""
    rel = 0.6
    n = int((dur + rel) * SR)
    t = np.arange(n) / SR
    att = 0.10 + 0.25 * (1 - vel)
    env = adsr(n, att, rel, dur)
    b = 1.2 + (2.0 + 5.0 * vel) * np.clip(t / (att * 2.5), 0, 1) * (0.85 + 0.15 * np.exp(-t / 0.4))
    for v, cents in enumerate((-4.0, 3.0)):
        f = f0 * 2 ** (cents / 1200) * (1 + 0.003 * np.sin(2 * np.pi * 4.8 * t + v) * np.clip((t - 0.4) / 0.8, 0, 1))
        sig = additive(f, n, lambda k: (1.0 / k) * np.exp(-(k - 1) / b), 16, fmax=7000)
        gl, gr = pan_gains(pan + (v - 0.5) * 0.25)
        add(bus, int(t0 * SR), sig * env * gain * 0.5, gl, gr)


def play_motif(bus, t0, beat, gain, vel=0.7, octave_shift=0, transpose=0, pan=0.0, inst="horn"):
    t = t0
    for f, d in motif_notes(octave_shift, transpose):
        if inst == "horn":
            horn_freq(bus, t, d * beat * 0.95, f, vel, gain, pan)
        else:
            n = int(4.5 * SR)
            tt = np.arange(n) / SR
            sig = sum(a * np.sin(2 * np.pi * f * r * tt) * np.exp(-tt / dd)
                      for r, a, dd in ((1.0, 1.0, 3.5), (2.0, 0.35, 2.2), (2.76, 0.5, 1.6), (4.07, 0.22, 1.0)))
            gl, gr = pan_gains(pan)
            add(bus, int(t * SR), sig * np.clip(tt / 0.002, 0, 1) * vel * gain, gl, gr)
        t += d * beat
    return t


def compose(n, ev, marks):
    """Partitur über die Filmzeit. marks: trench_in, trench_out, stingers (Zeiten)."""
    mus = np.zeros((n, 2))
    charge, fire, impact = ev["charge"], ev["fire"], ev["impact"]
    tin, tout = marks["trench_in"], marks["trench_out"]

    # --- 1 Orbit (0–24 s): weite Flächen, Glockenfragmente des Motivs
    strings(mus, ["D2", "A2", "F3", "E4"], 0.0, 8.5, 0.16, att=3.5)
    strings(mus, ["Bb1", "F2", "D3", "A3", "E4"], 8.0, 15.5, 0.15, att=2.5)
    strings(mus, ["D2", "G2", "Bb3", "A4"], 15.0, 20.5, 0.15, att=2.5)
    strings(mus, ["A1", "E2", "D3", "E4"], 20.0, 23.0, 0.15, att=2.0)
    strings(mus, ["A1", "E2", "C#3", "E4"], 23.0, 26.0, 0.15, att=1.5)
    play_motif(mus, 4.0, 0.55, 0.05, vel=0.6, octave_shift=1, inst="bell", pan=-0.3)
    play_motif(mus, 14.5, 0.55, 0.04, vel=0.5, octave_shift=1, transpose=-2, inst="bell", pan=0.35)

    # --- 2 Abstieg (24–56 s): Streicher wachsen, Horn stellt das Motiv vor
    for i, (ch, a, b) in enumerate([(["D2", "A2", "D3", "F3", "A3"], 25.0, 31.0), (["C2", "G2", "C3", "E3", "G3"], 31.0, 35.0),
                                    (["Bb1", "F2", "D3", "F3", "Bb3"], 35.0, 39.0), (["A1", "E2", "C#3", "E3", "A3"], 39.0, 43.0),
                                    (["D2", "A2", "D3", "F3", "A3"], 43.0, 47.0), (["Bb1", "F2", "D3", "G3", "Bb3"], 47.0, 51.0),
                                    (["G1", "D2", "Bb2", "D3", "G3"], 51.0, 54.0), (["A1", "E2", "C#3", "G3", "A3"], 54.0, 57.0)]):
        strings(mus, ch, a, b, 0.17 + 0.012 * i, att=1.5, rel=2.0, bright=4.0 + 0.4 * i)
    play_motif(mus, 28.0, 0.75, 0.16, vel=0.55)
    play_motif(mus, 42.0, 0.75, 0.18, vel=0.7, transpose=2)

    # --- 3 Graben: Ostinato 3+3+2 bei 120 BPM, Takte ausgerichtet auf die Einfahrt
    beat = 0.5
    bar = 4 * beat
    grid0 = tin - 6 * bar
    roots = ["D2", "Bb1", "C2", "A1", "D2", "F2", "G1", "A1"]
    chords = [["D3", "F3", "A3", "D4"], ["Bb2", "D3", "F3", "Bb3"], ["C3", "E3", "G3", "C4"], ["A2", "C#3", "E3", "A3"],
              ["D3", "F3", "A3", "D4"], ["F3", "A3", "C4", "F4"], ["G2", "Bb2", "D3", "G3"], ["A2", "C#3", "E3", "G3"]]
    pattern = [(0, 0, 1.0), (1, 0, 0.55), (2, 0, 0.6), (3, 12, 0.95), (4, 0, 0.55), (5, 0, 0.6), (6, 12, 0.95), (7, 10, 0.7)]
    k = 0
    while True:
        tb = grid0 + k * bar
        if tb >= tout + 0.5:
            break
        idx = (k // 2) % len(roots)
        cresc = np.clip((tb - grid0) / (tin - grid0 + 6.0), 0.25, 1.0)
        for e, semi, v in pattern:
            te = tb + e * beat / 2
            f = hz(roots[idx]) * 2 ** (semi / 12)
            pluck(mus, te, f, v, 0.10 * cresc)
        if k % 2 == 0:
            strings(mus, chords[idx], tb, tb + 2 * bar - 0.1, 0.13 * cresc, att=0.5, rel=1.0, bright=6.0)
        if tb >= tin - 0.01:
            drum(mus, tb, 48, 1.0, 0.33, decay=0.5)
            drum(mus, tb + 3 * beat / 2, 70, 0.6, 0.20, decay=0.25, pan=-0.4)
            drum(mus, tb + 6 * beat / 2, 64, 0.7, 0.22, decay=0.3, pan=0.4)
        k += 1
    # horn fragments in the trench (first four notes of the motif)
    for t0, tr in ((tin + 8 * bar, 0), (tin + 12 * bar, 3)):
        t = t0
        for f, d in motif_notes(0, tr)[:4]:
            horn_freq(mus, t, d * beat * 0.95, f, 0.8, 0.2)
            t += d * beat
    # stingers on the close passes: drum + brass stab, snapped to the eighth grid
    for ts in marks["stingers"]:
        tq = grid0 + round((ts - grid0) / (beat / 2)) * (beat / 2)
        drum(mus, tq, 42, 1.0, 0.45, decay=0.9)
        for nm in ("D3", "A3", "D4", "F4"):
            horn(mus, tq, 0.35, nm, 1.0, 0.13)
    # exit: last big hit and a held chord into the reveal
    tq = grid0 + round((tout - grid0) / bar) * bar
    drum(mus, tq, 38, 1.0, 0.5, decay=1.5)

    # --- 4 Enthüllung: breites Motiv in Vergrößerung, Chor
    rv = tq
    harm = [(["D2", "A2", "D3", "F3", "A3"], 0.0, 4.5), (["C2", "G2", "C3", "E3", "G3"], 4.5, 6.0),
            (["F1", "C2", "F2", "A2", "C3", "F3"], 6.0, 10.5), (["A1", "E2", "A2", "C#3", "E3"], 10.5, 13.5),
            (["Bb1", "F2", "Bb2", "D3", "F3"], 13.5, 16.5), (["A1", "E2", "A2", "C#3", "E3", "A3"], 16.5, 23.0)]
    for ch, a, b in harm:
        strings(mus, ch, rv + a, rv + b, 0.2, att=1.0, rel=1.8, bright=6.5)
    play_motif(mus, rv, 1.5, 0.24, vel=0.95, pan=-0.1)
    play_motif(mus, rv, 1.5, 0.16, vel=0.9, octave_shift=-1, pan=0.15)
    choir(mus, ["A3", "D4", "F4"], rv + 6.0, rv + 13.5, 0.14)
    choir(mus, ["A3", "C#4", "E4"], rv + 13.5, charge + 2.0, 0.14)

    # --- 5 Laden: Cluster-Tremolo steigt, Herzschlag beschleunigt, Stille vor dem Feuern
    cut = fire - 0.35
    L = cut - charge
    nn = int((L + 0.4) * SR)
    tt = np.arange(nn) / SR
    rate = 7 + 9 * np.clip(tt / L, 0, 1)
    trem = 0.6 + 0.4 * np.sin(2 * np.pi * np.cumsum(rate) / SR)
    cres = np.clip(tt / L, 0, 1) ** 1.5 * (tt < L)
    for j, nm in enumerate(("D3", "Eb3", "E3", "A3", "Bb3", "D4")):
        f0 = hz(nm)
        f = f0 * 2 ** (np.clip(tt / L, 0, 1) * (2 + j) / 12)
        sig = additive(f, nn, lambda k: (1.0 / k) * np.exp(-(k - 1) / 5.0), 14)
        gl, gr = pan_gains((j / 5 - 0.5) * 1.4)
        add(mus, int(charge * SR), sig * trem * cres * 0.07, gl, gr)
    tb, period = charge + 1.0, 1.0
    while tb < cut - 0.1:
        drum(mus, tb, 40, 0.8, 0.28, decay=0.35)
        drum(mus, tb + 0.22 * period, 40, 0.5, 0.2, decay=0.3)
        period = max(period * 0.93, 0.34)
        tb += period
    mus[int(cut * SR) : int((impact + 3.5) * SR)] = 0.0  # Stille: Feuer und Einschlag gehören den Effekten

    # --- 6 Nachwirkung: Klage, Motiv in Umkehrung, Ausklang
    t6 = impact + 4.0
    strings(mus, ["D2", "A2", "F3", "E4"], t6, t6 + 9, 0.17, att=4.0, rel=3.0, bright=3.0)
    strings(mus, ["D2", "Bb2", "F3", "D4"], t6 + 8.5, t6 + 16, 0.16, att=2.5, rel=3.0, bright=3.0)
    strings(mus, ["D2", "G2", "Bb2", "E4"], t6 + 15.5, t6 + 22, 0.15, att=2.5, rel=3.0, bright=3.0)
    strings(mus, ["D2", "A2", "D3", "F3", "E4"], t6 + 21.5, t6 + 34, 0.15, att=3.0, rel=5.0, bright=2.6)
    t = t6 + 5.0
    for nm, d in (("D4", 3.0), ("E4", 1.0), ("B3", 2.5), ("C4", 1.5), ("F#4", 2.0), ("G4", 5.0)):  # Umkehrung
        horn(mus, t, d * 0.95, nm, 0.45, 0.17, pan=0.1)
        t += d
    bell(mus, t6 + 24.0, "D5", 0.5, 0.05, pan=-0.3)
    bell(mus, t6 + 26.5, "A5", 0.4, 0.04, pan=0.3)
    return mus


# ------------------------------------------------------------------ ships
SHIP_C = 2.0  # "Schallgeschwindigkeit" für den Doppler [km/s]


def ship_voice(cls, n, f_dop, seed):
    """Grundklang je Klasse; f_dop: Doppler-Faktor pro Sample."""
    r = np.random.default_rng(seed)
    t = np.arange(n) / SR
    if cls == 2:     # Ringläufer: heller Ringantrieb, Pulsieren, Rauschen
        f0 = 520 + 120 * r.random()
        ph = 2 * np.pi * np.cumsum(f0 * f_dop) / SR
        whine = np.sin(ph) + 0.4 * np.sin(2 * ph + 1) + 0.25 * np.sin(3.02 * ph)
        roar = bp(r.standard_normal(n), 180, 3500) * (1 + 0.25 * np.sin(2 * np.pi * 31 * t))
        return whine * 0.35 + roar * 1.0, 1.0
    if cls == 3:     # Pflugfregatte: tiefes Pochen, schwere Harmonische
        f0 = 44 + 6 * r.random()
        ph = 2 * np.pi * np.cumsum(f0 * f_dop) / SR
        throb = sum(np.sin(k * ph + k) / k for k in range(1, 9)) * (0.7 + 0.3 * np.sin(2 * np.pi * 2.6 * t))
        rumble = lp(r.standard_normal(n), 450) * 2.0
        return throb * 0.8 + rumble, 1.6
    if cls == 4:     # Lastträger: Subbass, breites Grollen
        f0 = 27 + 4 * r.random()
        ph = 2 * np.pi * np.cumsum(f0 * f_dop) / SR
        drone = np.sin(ph) + 0.5 * np.sin(2 * ph + 0.5) + 0.3 * np.sin(3 * ph + 1.0)
        rumble = lp(r.standard_normal(n), 160) * 3.0
        return drone + rumble, 2.2
    # kleiner Verkehr (Klasse 0/1): eigener Ton pro Schiff
    f0 = 260 + 320 * r.random()
    ph = 2 * np.pi * np.cumsum(f0 * f_dop) / SR
    whine = np.sin(ph) + 0.3 * np.sin(2 * ph)
    noise = bp(r.standard_normal(n), 300, 2500)
    return whine * 0.3 + noise * 0.8, 0.7


def render_ships(fx, ft, ships_rows, n):
    """Jedes Schiff: Lautstärke nach Größe/Abstand, Doppler, Richtung (Pegel + Laufzeit),
    Dämpfung hinter der Kamera und mit der Entfernung (Luft, künstlerisch)."""
    by = collections.defaultdict(list)
    for r in ships_rows:
        by[int(r["id"])].append(r)
    report = []
    for sid, rows in sorted(by.items()):
        fr = np.array([int(r["frame"]) for r in rows])
        tt = np.array([float(r["t"]) for r in rows])
        cls = int(float(rows[0]["cls"]))
        L = float(rows[0]["L"])
        d = np.maximum(np.array([float(r["dist"]) for r in rows]), 0.004)
        cl = np.array([float(r["close"]) for r in rows])
        az = np.array([float(r["az"]) for r in rows])
        thr = np.array([float(r["thr"]) for r in rows])
        # gaps in the track (out of range) split it into segments
        cuts = np.where(np.diff(fr) > 1)[0]
        segs = np.split(np.arange(len(fr)), cuts + 1)
        for sg in segs:
            if len(sg) < 3:
                continue
            a_t, b_t = tt[sg[0]], tt[sg[-1]]
            i0 = int(a_t * SR)
            m = int((b_t - a_t) * SR)
            if m < SR // 10:
                continue
            ts = a_t + np.arange(m) / SR
            loud_k = {0: 0.5, 1: 0.6, 2: 1.0, 3: 0.55, 4: 0.35}.get(cls, 0.5)
            g = np.clip(L / d[sg] * loud_k, 0, 1.6)
            g = g ** 0.9 * (0.6 + 0.4 * thr[sg])
            if g.max() < 0.01:
                continue
            gs = np.interp(ts, tt[sg], smooth(g, 2))
            # fade at the segment ends (entering/leaving range)
            fe = np.clip(np.minimum(ts - a_t, b_t - ts) / 0.4, 0, 1)
            gs *= fe
            dop = np.interp(ts, tt[sg], smooth(1.0 / np.clip(1.0 - cl[sg] / SHIP_C, 0.5, 2.0), 2))
            # azimuth unwrapped so a pass behind the camera does not jump
            azs = np.interp(ts, tt[sg], np.unwrap(az[sg]))
            pan = np.sin(azs)
            behind = np.clip(-np.cos(azs), 0, 1)
            dist = np.interp(ts, tt[sg], d[sg])
            sig, lvl = ship_voice(cls, m, dop, sid)
            sig = sig / (np.std(sig) + 1e-9) * lvl
            # pass-by whoosh: air noise that only rises within a few ship lengths
            prox = np.clip((5.0 * L / dist) ** 2, 0, 1)
            if prox.max() > 0.02:
                wn = bp(np.random.default_rng(sid + 7).standard_normal(m), 350, 7000)
                sig = sig + wn / (np.std(wn) + 1e-9) * prox * 2.2
            # air/distance and behind-the-camera muffling: crossfade to a low-passed copy
            muff = np.clip(0.6 * behind + np.clip(np.log10(dist / (6 * L)), 0, 1.5) / 1.5 * 0.7, 0, 1)
            sig_lp = lp(sig, 500)
            base = sig * (1 - muff) + sig_lp * muff
            # head shadow on the far ear, interaural delay up to 0.5 ms
            far_lp = lp(base, 1800)
            gl, gr = pan_gains(pan)
            shL = np.clip(pan, 0, 1) * 0.6   # source right -> left ear shadowed
            shR = np.clip(-pan, 0, 1) * 0.6
            left = base * (1 - shL) + far_lp * shL
            right = base * (1 - shR) + far_lp * shR
            itd = (pan * 0.0005 * SR)
            idx = np.arange(m, dtype=float)
            left = np.interp(idx - np.clip(itd, 0, None), idx, left)
            right = np.interp(idx - np.clip(-itd, 0, None), idx, right)
            k = 0.33 * gs
            a, b = max(i0, 0), min(i0 + m, n)
            fx[a:b, 0] += (left * k * gl)[a - i0 : b - i0]
            fx[a:b, 1] += (right * k * gr)[a - i0 : b - i0]
            report.append((sid, cls, round(float(dist.min()) * 1000), round(float(ts[np.argmin(dist)]), 1), round(float(g.max()), 2)))
    return report


# ------------------------------------------------------------------ bridges
def bridge_pass(fx, tb, seed, width_k=1.0):
    r = np.random.default_rng(1000 + seed)
    pre, post = 1.1, 1.6
    m = int((pre + post) * SR)
    t = np.arange(m) / SR - pre
    i0 = int((tb - pre) * SR)
    # approach and recede: noise whose brightness peaks at the pass
    nl, nr = r.standard_normal(m), r.standard_normal(m)
    env = np.exp(-(t / 0.35) ** 2) * 0.9 + np.exp(-np.abs(t) / 0.5) * 0.4
    air_l = bp(nl, 250, 6000) * env
    air_r = bp(0.7 * nl + 0.7 * nr, 250, 6000) * env
    # low "whump" of the mass overhead
    f = 38 + 20 * r.random()
    whump = np.sin(2 * np.pi * f * np.clip(t, 0, None)) * np.exp(-np.clip(t, 0, None) / 0.35) * (t > 0) * 1.6
    whump += lp(r.standard_normal(m), 120) * np.exp(-(t / 0.12) ** 2) * 2.5
    # metal resonance of the structure: three seeded inharmonic partials
    ring = np.zeros(m)
    for k in range(3):
        fr_ = 180 + 650 * r.random()
        ring += np.sin(2 * np.pi * fr_ * np.clip(t, 0, None) + r.uniform(0, 6)) * np.exp(-np.clip(t, 0, None) / (0.5 + 0.8 * r.random()))
    ring *= (t > 0) * 0.35
    # the bridge passes overhead: the image widens at the pass, collapses after
    wide = np.clip(1 - np.abs(t) / 0.6, 0, 1)
    sigL = air_l * (1 + 0.5 * wide) + whump + ring * 0.8
    sigR = air_r * (1 + 0.5 * wide) + whump + ring * 1.0
    a, b = max(i0, 0), min(i0 + m, len(fx))
    fx[a:b, 0] += sigL[a - i0 : b - i0] * 0.12 * width_k
    fx[a:b, 1] += sigR[a - i0 : b - i0] * 0.12 * width_k


# ------------------------------------------------------------------ main
def main():
    cam_path, ships_path, shot_path, out_path = sys.argv[1:5]
    stem_dir = sys.argv[5] if len(sys.argv) > 5 else None
    ev, dur = load_events(shot_path)
    n = int(dur * SR)
    t = np.arange(n) / SR
    charge, converge, fire, impact = ev["charge"], ev["converge"], ev["fire"], ev["impact"]
    breakup = ev.get("breakup", impact + 1.6)

    rows = list(csv.DictReader(open(cam_path)))
    ft = np.array([float(r["t"]) for r in rows])
    col = lambda k: np.array([float(r[k]) for r in rows])
    speed, alt = col("speed"), np.maximum(col("alt_surface"), 0.02)
    trench, tz, latright = col("trench"), col("tz"), col("latright")
    tr_idx = np.where(trench > 0.5)[0]
    trench_in = float(ft[tr_idx[0]]) if len(tr_idx) else 61.0
    trench_out = float(ft[tr_idx[-1]]) if len(tr_idx) else 89.0

    ships_rows = list(csv.DictReader(open(ships_path)))
    # close passes for the music: minima of distance below 4 ship lengths and 120 m
    by = collections.defaultdict(list)
    for r in ships_rows:
        by[int(r["id"])].append(r)
    stingers = []
    for sid, rr in by.items():
        d = np.array([float(r["dist"]) for r in rr])
        i = int(np.argmin(d))
        L = float(rr[0]["L"])
        if d[i] < max(min(4 * L, 0.12), 1.3 * L) and int(float(rr[0]["cls"])) >= 2:
            stingers.append(float(rr[i]["t"]))
    stingers = sorted(stingers)
    merged = []
    for s in stingers:
        if not merged or s - merged[-1] > 1.0:
            merged.append(s)
    print(f"Graben {trench_in:.1f}–{trench_out:.1f} s, Akzente bei {merged}")

    # ---------------- music
    mus = compose(n, ev, {"trench_in": trench_in, "trench_out": trench_out, "stingers": merged})
    hall = hall_ir(4.5, 3.8, 1.6, 0.035, [(0.021, 0.5), (0.034, -0.4), (0.047, 0.3)], 5)
    mus_wet = np.stack([convolve(mus[:, 0], hall[:, 0]), convolve(mus[:, 1], hall[:, 1])], 1)
    mus = (mus * 0.75 + mus_wet * 0.35) * 0.8

    # ---------------- foley
    fx = np.zeros((n, 2))
    amb = np.zeros((n, 2))
    # wind/air by felt speed; in the trench it leans to the nearer wall
    feel = smooth(speed / (alt + 0.15), 4)
    feel_t = np.interp(t, ft, feel)
    feel_n = np.clip(np.log1p(feel_t) / np.log1p(np.percentile(feel, 98)), 0, 1.2)
    w = feel_n ** 1.5
    nl, nr = rng.standard_normal(n), rng.standard_normal(n)
    nc = rng.standard_normal(n)
    wl, wr = 0.6 * nl + 0.8 * nc, 0.6 * nr + 0.8 * nc
    for chan, src in ((0, wl), (1, wr)):
        low, mid, hi = lp(src, 180), bp(src, 300, 2500), bp(src, 2000, 9000)
        amb[:, chan] = (low * (0.05 + 0.22 * w) + mid * 0.11 * w**2 + hi * 0.03 * w**3) * 2.0
    dp = np.maximum(0.40 - tz, 0.03)   # distance to the +tz wall [km]
    dm = np.maximum(tz + 0.40, 0.03)
    lean = np.where(trench > 0.5, (1 / dp - 1 / dm) / (1 / dp + 1 / dm) * latright, 0.0)
    lean_t = np.clip(np.interp(t, ft, smooth(lean, 6)), -1, 1) * 0.7
    amb[:, 0] *= 1 - 0.5 * lean_t
    amb[:, 1] *= 1 + 0.5 * lean_t
    # machine hum of the trench, slightly different per side
    tre = np.interp(t, ft, smooth(trench, 24))
    hum_l = (np.sin(2 * np.pi * 55 * t) * 0.5 + np.sin(2 * np.pi * 110.3 * t) * 0.25) * (0.6 + 0.4 * np.sin(2 * np.pi * 3.1 * t))
    hum_r = (np.sin(2 * np.pi * 55.2 * t + 1) * 0.5 + np.sin(2 * np.pi * 109.8 * t) * 0.25) * (0.6 + 0.4 * np.sin(2 * np.pi * 2.9 * t + 1))
    amb[:, 0] += hum_l * tre * 0.04
    amb[:, 1] += hum_r * tre * 0.04

    # bridges: one pass each, with its own seed
    bys = [(float(r["t"]), int(r["bridgeseed"])) for r in rows if r["bridge"] == "1"]
    for tb, seed in bys:
        bridge_pass(fx, tb, seed)
    print("Brücken:", [round(b[0], 1) for b in bys])

    rep = render_ships(fx, ft, ships_rows, n)
    loud = sorted(rep, key=lambda x: -x[4])[:8]
    print("Schiffe (id, Klasse, min. Abstand m, bei s, Pegel):", loud)

    # events: charge riser, convergence hits, discharge, impact/breakup, debris
    seg = (t >= charge) & (t < fire + 0.2)
    tt = t[seg] - charge
    Lc = fire - charge
    f = 60 * 2 ** (tt / Lc * 3.0)
    ph = 2 * np.pi * np.cumsum(f) / SR
    riser = (np.sin(ph) + 0.4 * np.sin(2 * ph + 0.3) + 0.2 * np.sign(np.sin(3 * ph))) * (tt / Lc) ** 2 * 0.2
    trem = 1 + 0.3 * np.sin(2 * np.pi * (2 + 10 * tt / Lc) * tt)
    fx[seg, 0] += riser * trem
    fx[seg, 1] += riser * trem
    for k in range(6):   # one per tower, across the stereo field
        tk = converge + k * 0.18
        m = int(0.5 * SR)
        t2 = np.arange(m) / SR
        s = np.sin(2 * np.pi * (90 + 20 * k) * t2) * np.exp(-t2 * 9) * 0.35
        gl, gr = pan_gains((k / 5 - 0.5) * 1.4)
        add(fx, int(tk * SR), s, gl, gr)
    m = int(3.5 * SR)
    t2 = np.arange(m) / SR
    sweep = np.sin(2 * np.pi * np.cumsum(140 * np.exp(-t2 * 1.2) + 30) / SR) * np.exp(-t2 * 0.9) * 0.5
    burst = lp(rng.standard_normal(m), 900) * np.exp(-t2 * 2.5) * 0.6
    add(fx, int(fire * SR), sweep + burst, 1.0, 1.0)
    for t0, g, decay in [(impact, 0.9, 1.2), (breakup, 1.0, 0.35)]:
        m = int(14 * SR)
        t2 = np.arange(m) / SR
        boom = np.sin(2 * np.pi * np.cumsum(45 * np.exp(-t2 * 0.8) + 22) / SR) * np.exp(-t2 * decay)
        rl = lp(rng.standard_normal(m), 120) * np.exp(-t2 * decay * 0.6) * 3.0
        rr = lp(rng.standard_normal(m), 120) * np.exp(-t2 * decay * 0.6) * 3.0
        crack = bp(rng.standard_normal(m), 800, 6000) * np.exp(-t2 * 6) * 0.6
        add(fx, int(t0 * SR), (boom + rl + crack) * g, 1.0, 0.0)
        add(fx, int(t0 * SR), (boom + rr + np.roll(crack, 480)) * g, 0.0, 1.0)
    segb = t > breakup
    tt = t[segb] - breakup
    ns = segb.sum()
    e = np.exp(-tt / 14)
    for chan in range(2):   # debris: independent crackle per side
        crackle = lp(bp(rng.standard_normal(ns), 1500, 7000) * (rng.random(ns) < 0.002) * 4, 4000)
        rumble = lp(rng.standard_normal(ns), 70) * 1.5
        fx[segb, chan] += (crackle * 0.4 + rumble * 0.3) * e

    # reverb sends: short metallic room in the trench, long dark space otherwise
    room = hall_ir(1.0, 0.7, 0.45, 0.006, [(0.009, 0.7), (0.014, -0.6), (0.023, 0.4), (0.031, -0.3)], 9)
    space = hall_ir(5.0, 4.5, 1.2, 0.05, [(0.06, 0.3)], 13)
    send_room = (tre * 0.45)[:, None]
    send_space = ((1 - tre) * 0.18)[:, None]
    src = fx + amb * 0.5
    wet = np.zeros_like(fx)
    for c in range(2):
        wet[:, c] = convolve(src[:, c] * send_room[:, 0], room[:, c]) + convolve(src[:, c] * send_space[:, 0], space[:, c])
    fx_bus = fx + amb + wet

    # ---------------- mix: music ducks under loud effects
    fx_env = np.sqrt(smooth(np.mean(fx**2, axis=1)[::480], 20))
    fx_env = np.interp(t, np.arange(len(fx_env)) * 480 / SR, fx_env)
    duck = 1.0 / (1.0 + 3.0 * np.clip(fx_env / (np.percentile(fx_env, 99) + 1e-9), 0, 1))
    mix = fx_bus + mus * (0.5 + 0.5 * duck)[:, None]

    # master: soft knee, limiter, fades
    mix = np.tanh(mix * 1.2) / 1.2
    mix *= np.clip(t / 1.5, 0, 1)[:, None] * np.clip((dur - t) / 4.0, 0, 1)[:, None]
    peak = np.abs(mix).max()
    mix *= 0.89 / max(peak, 1e-6)
    write_wav(out_path, mix)
    if stem_dir:
        sc = 0.89 / max(peak, 1e-6) / 1.2
        write_wav(f"{stem_dir}/stem_musik.wav", np.tanh(mus * (0.5 + 0.5 * duck)[:, None] * 1.2) * sc)
        write_wav(f"{stem_dir}/stem_effekte.wav", np.tanh(fx_bus * 1.2) * sc)
    rms = lambda x: 20 * np.log10(np.sqrt(np.mean(x**2)) + 1e-12)
    print(f"ton: {out_path} {dur:.1f}s  RMS gesamt {rms(mix):.1f} dBFS, Musik {rms(mus):.1f}, Effekte {rms(fx_bus):.1f}")


if __name__ == "__main__":
    main()
