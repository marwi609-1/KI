"""Temp-Ton für Checkpoint 1, vollständig synthetisiert (keine Samples).

Liest das Kamera-CSV (ksr camdump) und die Events aus scene/shot.txt und baut:
- Flächen (Drone): tiefe Sinus-/Rauschflächen, Akkord wechselt mit den Akten
- Whooshes: gefiltertes Rauschen, Lautstärke/Helligkeit folgen der Kamera-
  geschwindigkeit relativ zur Höhe (gefühlte Geschwindigkeit)
- Graben: Vorbeiflug-Akzente an Brücken, pulsierender Maschinenbrumm
- Laden/Konvergenz/Feuer: steigender Riser, Puls, Impact-Donner, Nachhall

Nutzung: uv run python scripts/audio.py CAM.csv scene/shot.txt OUT.wav
"""

import csv
import sys
import wave

import numpy as np

SR = 48000


def load_events(path):
    ev = {}
    dur = 165.0
    for line in open(path, encoding="utf-8"):
        line = line.split("#")[0].split()
        if not line:
            continue
        if line[0] == "event":
            ev[line[1]] = float(line[2])
        elif line[0] == "duration":
            dur = float(line[1])
    return ev, dur


def lp_fast(x, cutoff):
    """Konstanter Tiefpass über FFT (für lange Flächen)."""
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / SR)
    X *= 1 / np.sqrt(1 + (f / cutoff) ** 4)
    return np.fft.irfft(X, len(x))


def bp_fast(x, lo, hi):
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / SR)
    H = 1 / np.sqrt(1 + (f / hi) ** 4) * (1 / np.sqrt(1 + (lo / np.maximum(f, 1e-3)) ** 4))
    return np.fft.irfft(X * H, len(x))


def env_at(t, pts):
    """Stückweise lineare Hüllkurve aus [(zeit, wert), ...]."""
    ts = np.array([p[0] for p in pts])
    vs = np.array([p[1] for p in pts])
    return np.interp(t, ts, vs)


def main():
    cam_path, shot_path, out_path = sys.argv[1:4]
    ev, dur = load_events(shot_path)
    n = int(dur * SR)
    t = np.arange(n) / SR
    rng = np.random.default_rng(7)

    rows = list(csv.DictReader(open(cam_path)))
    ft = np.array([float(r["t"]) for r in rows])
    speed = np.array([float(r["speed"]) for r in rows])
    alt = np.maximum(np.array([float(r["alt_surface"]) for r in rows]), 0.02)
    # gefühlte Geschwindigkeit: Geschwindigkeit / Abstand zur Oberfläche
    feel = speed / (alt + 0.15)
    feel = np.convolve(feel, np.ones(9) / 9, mode="same")
    feel_t = np.interp(t, ft, feel)
    feel_n = np.clip(np.log1p(feel_t) / np.log1p(np.percentile(feel, 98)), 0, 1.2)

    charge, converge, fire, impact = ev["charge"], ev["converge"], ev["fire"], ev["impact"]
    breakup = ev.get("breakup", impact + 1.6)
    trench_in, trench_out = 61.0, 89.0

    out = np.zeros((n, 2))

    # --- Flächen: Akkordwechsel pro Akt (D-Moll-artig, eigene Stimmführung)
    def pad(freqs, a, b, gain, fade=4.0):
        seg = (t >= a - fade) & (t <= b + fade)
        tt = t[seg]
        e = np.clip((tt - (a - fade)) / fade, 0, 1) * np.clip(((b + fade) - tt) / fade, 0, 1)
        sig = np.zeros(len(tt))
        for i, f in enumerate(freqs):
            det = 1 + 0.002 * np.sin(2 * np.pi * 0.07 * tt + i)
            sig += np.sin(2 * np.pi * f * det * tt + i * 1.3) * (1 / (1 + i * 0.6))
            sig += 0.3 * np.sin(2 * np.pi * f * 2.001 * tt + i)
        out[seg, 0] += sig * e * gain
        out[seg, 1] += np.roll(sig, 240) * e * gain

    pad([36.7, 55.0, 73.4, 87.3], 0, 26, 0.05)          # Orbit: weit, ruhig
    pad([41.2, 61.7, 82.4, 98.0], 24, 56, 0.045)        # Abstieg
    pad([36.7, 46.2, 73.4, 92.5], 56, 92, 0.04)         # Graben (dunkler)
    pad([43.65, 65.4, 87.3, 110.0], 90, 121, 0.05)      # Enthüllung
    pad([32.7, 49.0, 65.4, 77.8], 129, dur, 0.06, 6)    # Nachwirkung

    # --- Rauschteppich + Whoosh nach gefühlter Geschwindigkeit
    noise = rng.standard_normal(n)
    low = lp_fast(noise, 180)
    mid = bp_fast(noise, 300, 2500)
    hi = bp_fast(rng.standard_normal(n), 2000, 9000)
    w = feel_n ** 1.5
    whoosh = low * (0.05 + 0.25 * w) + mid * 0.12 * w ** 2 + hi * 0.03 * w ** 3
    pan = 0.15 * np.sin(2 * np.pi * 0.05 * t)
    out[:, 0] += whoosh * (1 - pan)
    out[:, 1] += whoosh * (1 + pan)

    # --- Graben: Maschinenbrumm + Vorbeiflug-Akzente (Brücken, Schiffe)
    hum_e = env_at(t, [(trench_in - 4, 0), (trench_in, 1), (trench_out, 1), (trench_out + 4, 0)])
    hum = (np.sin(2 * np.pi * 55 * t) * 0.5 + np.sin(2 * np.pi * 110.3 * t) * 0.25) * (0.6 + 0.4 * np.sin(2 * np.pi * 3.1 * t))
    out[:, 0] += hum * hum_e * 0.05
    out[:, 1] += hum * hum_e * 0.05
    # Brückendurchflüge aus dem Kamera-CSV (ksr camdump), sonst Raster als Rückfall
    bys = np.array([float(r["t"]) for r in rows if r.get("bridge", "0") == "1"])
    if len(bys) == 0:
        bys = np.arange(trench_in + 1.2, trench_out - 0.5, 1.6)
        bys = bys + rng.uniform(-0.4, 0.4, len(bys))
    # Schiffe, die nah an der Kamera vorbeiziehen: lokale Minima des Abstands < 160 m
    if rows and "shipdist" in rows[0]:
        sd = np.array([float(r["shipdist"]) for r in rows])
        for i in range(1, len(sd) - 1):
            if sd[i] < 0.16 and sd[i] <= sd[i - 1] and sd[i] < sd[i + 1]:
                bys = np.append(bys, ft[i])
    bys = np.sort(bys)
    print("Vorbeiflüge:", len(bys), "bei", np.round(bys, 1))
    for i, tb in enumerate(bys):
        a = int((tb - 0.6) * SR)
        b = int((tb + 0.6) * SR)
        if a < 0 or b > n:
            continue
        tt = np.linspace(-1, 1, b - a)
        e = np.exp(-(tt * 2.2) ** 2)
        s = bp_fast(rng.standard_normal(b - a), 400 + 300 * (i % 3), 4000) * e * 0.5
        side = 1 if i % 2 else -1
        out[a:b, 0] += s * (1 - 0.6 * side * tt)
        out[a:b, 1] += s * (1 + 0.6 * side * tt)

    # --- Laden: Riser (Tonhöhe steigt), Konvergenz-Puls
    seg = (t >= charge) & (t < fire + 0.2)
    tt = t[seg] - charge
    L = fire - charge
    f = 60 * 2 ** (tt / L * 3.0)
    ph = 2 * np.pi * np.cumsum(f) / SR
    riser = (np.sin(ph) + 0.4 * np.sin(2 * ph + 0.3) + 0.2 * np.sign(np.sin(3 * ph))) * (tt / L) ** 2 * 0.22
    trem = 1 + 0.3 * np.sin(2 * np.pi * (2 + 10 * tt / L) * tt)
    out[seg, 0] += riser * trem
    out[seg, 1] += riser * trem
    # Konvergenz: sechs kurze Schläge (einer pro Turm)
    for k in range(6):
        tk = converge + k * 0.18
        a = int(tk * SR)
        b = min(n, a + int(0.5 * SR))
        tt2 = np.arange(b - a) / SR
        s = np.sin(2 * np.pi * (90 + 20 * k) * tt2) * np.exp(-tt2 * 9) * 0.35
        out[a:b, 0] += s
        out[a:b, 1] += s

    # --- Feuer: Entladung (tiefer Sweep + Rauschstoß)
    a = int(fire * SR)
    b = min(n, a + int(3.5 * SR))
    tt2 = np.arange(b - a) / SR
    sweep = np.sin(2 * np.pi * np.cumsum(140 * np.exp(-tt2 * 1.2) + 30) / SR) * np.exp(-tt2 * 0.9) * 0.5
    burst = lp_fast(rng.standard_normal(b - a), 900) * np.exp(-tt2 * 2.5) * 0.6
    out[a:b, 0] += sweep + burst
    out[a:b, 1] += sweep + burst

    # --- Einschlag und Zerbrechen: Donner, Grollen, langer Nachhall
    for t0, g, decay in [(impact, 0.9, 1.2), (breakup, 1.0, 0.35)]:
        a = int(t0 * SR)
        b = min(n, a + int(14 * SR))
        tt2 = np.arange(b - a) / SR
        boom = np.sin(2 * np.pi * np.cumsum(45 * np.exp(-tt2 * 0.8) + 22) / SR) * np.exp(-tt2 * decay)
        rumble = lp_fast(rng.standard_normal(b - a), 120) * np.exp(-tt2 * decay * 0.6) * 3.0
        crack = bp_fast(rng.standard_normal(b - a), 800, 6000) * np.exp(-tt2 * 6) * 0.6
        sig = (boom + rumble + crack) * g
        out[a:b, 0] += sig
        out[a:b, 1] += np.roll(sig, 480)
    # Nachwirkung: langsam zerfallendes Knistern (Trümmer)
    seg = t > breakup
    tt = t[seg] - breakup
    crackle = bp_fast(rng.standard_normal(seg.sum()), 1500, 7000) * (rng.random(seg.sum()) < 0.002) * 4
    crackle = lp_fast(crackle, 4000)
    rumble = lp_fast(rng.standard_normal(seg.sum()), 70) * 1.5
    e = np.exp(-tt / 14)
    out[seg, 0] += (crackle * 0.4 + rumble * 0.3) * e
    out[seg, 1] += (np.roll(crackle, 300) * 0.4 + rumble * 0.3) * e

    # --- Master: sanfte Sättigung, Normalisierung, Ein-/Ausblendung
    out = np.tanh(out * 1.3)
    out *= np.clip(t / 2.0, 0, 1)[:, None] * np.clip((dur - t) / 4.0, 0, 1)[:, None]
    out /= max(1e-6, np.abs(out).max()) / 0.89
    pcm = (out * 32767).astype(np.int16)
    with wave.open(out_path, "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(pcm.tobytes())
    print(f"audio: {out_path} {dur:.1f}s")


if __name__ == "__main__":
    main()
