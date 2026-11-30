#!/usr/bin/env python3
"""
zeta_vortex.py – Die verborgene Geometrie der Zeta-Nullstellen als Animation.

Alle Punkte/Linien werden aus den Imaginärteilen gamma_n der nicht-trivialen
Nullstellen rho_n = 1/2 + i*gamma_n der Riemannschen Zeta-Funktion abgeleitet.
Die Nullstellen werden beim Start mit der Riemann-Siegel-Formel selbst
berechnet (Vorzeichenwechsel von Z(t) + Bisektion) – keine externen Daten,
keine Zufallszahlen: gleiche Parameter -> bitidentisches Ergebnis.

Abhängigkeiten:  numpy (Pflicht), ffmpeg-Binary (für MP4),
                 pygame ODER matplotlib (nur für --mode show).

Beispiele:
    python zeta_vortex.py                                  # 1280x720, 30 fps -> zeta_vortex.mp4
    python zeta_vortex.py --res 1920x1080 --fps 60 --particles 30000
    python zeta_vortex.py --mode show --res 960x540        # interaktive Anzeige
    python zeta_vortex.py --mode still --time 41 --out f.png   # Einzelbild
"""

from __future__ import annotations

import argparse
import multiprocessing as mp
import os
import shutil
import struct
import subprocess
import sys
import time
import zlib
from dataclasses import dataclass

import numpy as np

TAU = 2.0 * np.pi
GOLDEN = (np.sqrt(5.0) - 1.0) / 2.0


# =============================================================================
# 1. Mathematische Quelle: Nullstellen der Zeta-Funktion (Riemann–Siegel)
# =============================================================================
def rs_theta(t: np.ndarray) -> np.ndarray:
    """Riemann–Siegel-Thetafunktion (asymptotische Reihe, für t > 10 sehr genau)."""
    return t / 2 * np.log(t / TAU) - t / 2 - np.pi / 8 + 1 / (48 * t) + 7 / (5760 * t**3)


def rs_Z(t: np.ndarray, chunk: int = 8192) -> np.ndarray:
    """Hardy-Z-Funktion Z(t) via Riemann–Siegel-Formel inkl. erstem Korrekturterm C0.

    Z(t) ist reell und hat genau dort Nullstellen, wo zeta(1/2 + it) = 0 ist.
    Vektorisiert, blockweise ausgewertet, um Speicher zu begrenzen.
    """
    t = np.asarray(t, dtype=np.float64)
    out = np.empty_like(t)
    for i in range(0, t.size, chunk):
        tc = t[i:i + chunk]
        a = np.sqrt(tc / TAU)
        N = np.floor(a).astype(np.int64)
        p = a - N
        n = np.arange(1, N.max() + 1, dtype=np.float64)
        phase = rs_theta(tc)[:, None] - tc[:, None] * np.log(n)[None, :]
        terms = np.cos(phase) / np.sqrt(n)[None, :]
        terms *= n[None, :] <= N[:, None]                       # nur n <= N(t)
        den = np.cos(TAU * p)
        den = np.where(np.abs(den) < 1e-12, 1e-12, den)          # hebbare Singularität
        c0 = np.cos(TAU * (p * p - p - 1 / 16)) / den
        sign = np.where(N % 2 == 1, 1.0, -1.0)                   # (-1)^(N-1)
        out[i:i + chunk] = 2 * terms.sum(axis=1) + sign * a**-0.5 * c0
    return out


def zeta_zeros(count: int, step: float = 0.04) -> np.ndarray:
    """Liefert die ersten ~count Nullstellen-Ordinaten gamma_n (14.1347, 21.0220, ...)."""
    # Obergrenze über die glatte Zählfunktion N(T) ≈ theta(T)/pi + 1 bestimmen
    T = 30.0
    while rs_theta(T) / np.pi + 1 < count * 1.02 + 40:
        T *= 1.15
    grid = np.arange(10.0, T, step)
    z = rs_Z(grid)
    idx = np.nonzero(np.signbit(z[:-1]) != np.signbit(z[1:]))[0]
    lo, hi, flo = grid[idx], grid[idx + 1], z[idx]
    for _ in range(36):                                          # vektorisierte Bisektion
        mid = 0.5 * (lo + hi)
        fm = rs_Z(mid)
        same = np.signbit(fm) == np.signbit(flo)
        lo, flo = np.where(same, mid, lo), np.where(same, fm, flo)
        hi = np.where(same, hi, mid)
    zeros = 0.5 * (lo + hi)
    if zeros.size < count:
        raise RuntimeError(f"nur {zeros.size} Nullstellen gefunden")
    return zeros[:count]


# =============================================================================
# 2. Hilfsfunktionen: Easing, Farbverlauf, Zeitintegration
# =============================================================================
def ss(a: float, b: float, t):
    """Smoothstep von a nach b (0..1, C1-stetig) – Basis aller weichen Übergänge."""
    x = np.clip((np.asarray(t, dtype=np.float64) - a) / (b - a), 0.0, 1.0)
    return x * x * (3 - 2 * x)


def frac(x):
    return x - np.floor(x)


# Farbverlauf: kühles Blau -> Violett -> Magenta -> Gelb -> Weiß (Zentrum)
PAL_POS = np.array([0.00, 0.28, 0.52, 0.78, 1.00])
PAL_COL = np.array([[0.12, 0.30, 1.00],
                    [0.48, 0.22, 1.00],
                    [1.00, 0.22, 0.72],
                    [1.00, 0.78, 0.30],
                    [1.00, 0.97, 0.90]])


def palette(s) -> np.ndarray:
    s = np.clip(np.asarray(s, dtype=np.float64), 0, 1)
    return np.stack([np.interp(s, PAL_POS, PAL_COL[:, c]) for c in range(3)], axis=-1)


def integrated(speed, t_end: float, dt: float = 0.005):
    """Gibt W(t) = ∫_0^t speed(τ) dτ zurück (Tabelle + Interpolation).

    Damit lassen sich Rotationen ruckfrei starten, abbremsen und stoppen:
    Winkel = Omega * W(t) statt Omega * t.
    """
    ts = np.arange(0.0, t_end + 2 * dt, dt)
    v = speed(ts)
    W = np.concatenate([[0.0], np.cumsum(0.5 * (v[1:] + v[:-1]) * dt)])
    return lambda t: float(np.interp(t, ts, W))


def plerp(r0, th0, r1, th1, a):
    """Interpolation in Polarkoordinaten über den kürzeren Winkelweg -> wirbelnde Morphs."""
    dth = (th1 - th0 + np.pi) % TAU - np.pi
    return r0 + (r1 - r0) * a, th0 + dth * a


# =============================================================================
# 3. Renderer: additives Splatting + Bloom (Glow) + Tonemapping, reines numpy
# =============================================================================
def _downsample(img: np.ndarray, f: int) -> np.ndarray:
    h, w = img.shape[:2]
    ph, pw = (-h) % f, (-w) % f
    if ph or pw:
        img = np.pad(img, ((0, ph), (0, pw), (0, 0)), mode="edge")
    h, w = img.shape[:2]
    return img.reshape(h // f, f, w // f, f, 3).mean(axis=(1, 3))


def _box_blur(img: np.ndarray, r: int, passes: int = 3) -> np.ndarray:
    """Separabler Boxfilter über kumulative Summen; 3 Durchläufe ≈ Gauß."""
    for _ in range(passes):
        for ax in (0, 1):
            pad = [(0, 0)] * 3
            pad[ax] = (r + 1, r)
            c = np.cumsum(np.pad(img, pad, mode="edge"), axis=ax)
            n = img.shape[ax]
            hi = np.take(c, np.arange(2 * r + 1, 2 * r + 1 + n), axis=ax)
            lo = np.take(c, np.arange(0, n), axis=ax)
            img = (hi - lo) / (2 * r + 1)
    return img


def _resize(img: np.ndarray, H: int, W: int) -> np.ndarray:
    """Bilineares Hochskalieren (separabel)."""
    h, w = img.shape[:2]
    y = np.clip((np.arange(H) + 0.5) * h / H - 0.5, 0, h - 1)
    y0 = np.floor(y).astype(int); y1 = np.minimum(y0 + 1, h - 1); fy = (y - y0)[:, None, None]
    img = img[y0] * (1 - fy) + img[y1] * fy
    x = np.clip((np.arange(W) + 0.5) * w / W - 0.5, 0, w - 1)
    x0 = np.floor(x).astype(int); x1 = np.minimum(x0 + 1, w - 1); fx = (x - x0)[None, :, None]
    return img[:, x0] * (1 - fx) + img[:, x1] * fx


class Canvas:
    """Sammelt Punkte (mit Farbe*Gewicht) eines Frames und rastert sie in EINEM Schritt.

    Weltkoordinaten: y in [-1, 1] (oben positiv), x in [-aspect, aspect].
    """

    def __init__(self, W: int, H: int):
        self.W, self.H = W, H
        self.scale = H / 2.0                         # Pixel pro Welteinheit
        ys, xs = np.mgrid[0:H, 0:W].astype(np.float32)
        self.r2 = (((xs + 0.5 - W / 2) / self.scale) ** 2 +
                   ((ys + 0.5 - H / 2) / self.scale) ** 2)
        self.res_gain = H / 720.0                    # Helligkeit unabhängig von Auflösung
        self.clear()

    def clear(self):
        self._x, self._y, self._c = [], [], []
        self._glow = np.zeros((self.H, self.W, 3), np.float32)

    def points(self, x, y, rgb, w):
        """Punkte hinzufügen. rgb: (3,) oder (n,3); w: Skalar oder (n,)."""
        x = np.asarray(x, np.float64).ravel()
        y = np.asarray(y, np.float64).ravel()
        w = np.broadcast_to(np.asarray(w, np.float64), x.shape)
        c = np.broadcast_to(np.asarray(rgb, np.float64), (x.size, 3)) * w[:, None]
        keep = w > 1e-4
        self._x.append(x[keep]); self._y.append(y[keep]); self._c.append(c[keep])

    def polylines(self, X, Y, rgb, w):
        """Kurvenbündel (K Kurven × M Samples). Gewicht ∝ Bogenlänge in Pixeln,
        damit Linien unabhängig von der Sample-Dichte gleichmäßig leuchten."""
        X = np.atleast_2d(X); Y = np.atleast_2d(Y)
        ds = np.hypot(np.diff(X, axis=1), np.diff(Y, axis=1)) * self.scale
        ds = np.concatenate([ds, ds[:, -1:]], axis=1)
        ds = np.minimum(ds, 3.0)                     # Lücken nicht überbelichten
        wt = ds * np.broadcast_to(np.asarray(w, np.float64), X.shape)
        rgb = np.broadcast_to(np.asarray(rgb, np.float64), X.shape + (3,))
        self.points(X, Y, rgb.reshape(-1, 3), wt.ravel())

    def glow(self, intensity: float, sigma: float, rgb):
        """Analytischer, weicher Lichtkern im Bildzentrum (z. B. Galaxienkern)."""
        if intensity > 1e-4:
            g = np.exp(-self.r2 / (2 * sigma * sigma))[..., None]
            self._glow += (intensity * g * np.asarray(rgb, np.float32)).astype(np.float32)

    def rasterize(self) -> np.ndarray:
        """Bilineares additives Splatting aller Punkte via np.bincount (sehr schnell)."""
        H, W, HW = self.H, self.W, self.H * self.W
        if not self._x:
            return self._glow.copy()
        x = np.concatenate(self._x) * self.scale + W / 2 - 0.5
        y = H / 2 - np.concatenate(self._y) * self.scale - 0.5
        c = np.concatenate(self._c) * self.res_gain
        ok = (x > -1) & (x < W) & (y > -1) & (y < H)
        x, y, c = x[ok], y[ok], c[ok]
        x0 = np.floor(x).astype(np.int64); y0 = np.floor(y).astype(np.int64)
        fx, fy = x - x0, y - y0
        idx_l, w_l = [], []
        for dx, dy, wt in ((0, 0, (1 - fx) * (1 - fy)), (1, 0, fx * (1 - fy)),
                           (0, 1, (1 - fx) * fy), (1, 1, fx * fy)):
            xi, yi = x0 + dx, y0 + dy
            m = (xi >= 0) & (xi < W) & (yi >= 0) & (yi < H)
            base = (yi * W + xi)[m]
            for ch in range(3):
                idx_l.append(base + ch * HW)
                w_l.append((wt * c[:, ch])[m])
        buf = np.bincount(np.concatenate(idx_l), weights=np.concatenate(w_l),
                          minlength=3 * HW)
        img = buf.reshape(3, H, W).transpose(1, 2, 0).astype(np.float32)
        return img + self._glow

    def finish(self, exposure: float = 1.4) -> np.ndarray:
        """Bloom-Pyramide (3 Ebenen) + filmisches Tonemapping -> uint8-RGB."""
        img = self.rasterize()
        H, W = self.H, self.W
        s = max(1, round(H / 720))                   # Blur-Radien mit Auflösung skalieren
        l1 = _downsample(img, 2)
        l2 = _downsample(l1, 4)
        l3 = _downsample(l2, 4)
        bloom = (0.55 * _resize(_box_blur(l1, 2 * s), H, W) +
                 0.45 * _resize(_box_blur(l2, 2 * s), H, W) +
                 0.40 * _resize(_box_blur(l3, 2 * s), H, W))
        hdr = img + bloom
        out = 1.0 - np.exp(-exposure * hdr)          # weiche Sättigung statt Clipping
        out = np.power(out, 1 / 1.25)
        return (np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8)


# =============================================================================
# 4. Szene: alle Phasen als Funktionen der (Story-)Zeit t in [0, 54] s
# =============================================================================
STORY = 54.0  # interne Dauer; --duration skaliert linear darauf


@dataclass
class Params:
    particles: int = 12000    # Punkte im Wirbel (je Punkt eine Nullstelle)
    axis_points: int = 48     # Nullstellen auf der Zahlengeraden (Phase 1)
    lines: int = 180          # Kurven im Spiral-/Kegelgebilde (Phase 2–3)
    line_samples: int = 360   # Abtastpunkte pro Kurve
    line_points: int = 700    # Punkte auf der gebogenen Linie (Phase 4)
    rays: int = 1800          # Strahlen im Starburst (Phase 7)
    exposure: float = 1.4


class ZetaScene:
    def __init__(self, gammas: np.ndarray, p: Params):
        self.p = p
        g = gammas
        self.g = g
        NP = p.particles

        # --- Phase 1: Nullstellen auf der vertikalen Achse --------------------
        ga = g[:p.axis_points]
        self.ax_y = -0.88 + 1.76 * (ga - ga[0]) / (ga[-1] - ga[0])
        self.ax_t = 0.6 + 5.6 * np.arange(p.axis_points) / p.axis_points

        # Deterministische "Pseudozufälle" aus den Nullstellen selbst
        # (gamma_n * alpha mod 1 ist gleichverteilt – Satz von Rademacher/Hlawka)
        self.h1 = frac(g * GOLDEN)
        self.h2 = frac(g * np.sqrt(2.0))
        self.h3 = frac(g * np.sqrt(3.0) / 7)

        # --- Phase 2–4: Kurvenbündel -----------------------------------------
        L = p.lines
        j = np.arange(L)
        self.l_anchor = j % p.axis_points
        self.l_r = 0.10 + 0.22 * self.h1[:L]                    # Bogenradius
        self.l_w = TAU * (0.55 + 0.9 * self.h2[:L])             # Krümmung/Windung
        self.l_sgn = np.where(self.h3[:L] < 0.5, 1.0, -1.0)     # nach oben/unten
        self.l_phi = TAU * j / L                                # Phase im Kegel
        self.l_tier = j // p.axis_points                        # 0,1 sofort; Rest später
        self.s = np.linspace(0.0, 1.0, p.line_samples)

        # --- Partikel (Phase 4–7) --------------------------------------------
        n = np.arange(NP)
        u = (n + 0.5) / NP
        self.col = palette(0.06 + 0.94 * (1 - u) ** 0.85)       # innen/unten warm, außen blau

        # A: leicht gebogene Linie; Abstände folgen der Nullstellenverteilung
        NL = min(p.line_points, NP)
        v = np.clip((g[:NP] - g[0]) / (g[NL - 1] - g[0]), 0, 1)
        self.A = np.stack([0.10 * ((-0.9 + 1.8 * v) ** 2) - 0.05 + 0.06 * v,
                           -0.9 + 1.8 * v], axis=1)
        self.NL = NL
        # Farbe auf der Linie: unten Gelb -> Rosa -> oben Blau
        self.col_line = palette(0.92 - 0.9 * v)

        # B: konzentrische Ringe (Ring k trägt 6k Punkte -> hexagonale Dichte)
        k = np.maximum(1, np.ceil((np.sqrt(9 + 12 * n) - 3) / 6)).astype(np.int64)
        k[0] = 0
        i_in = n - (3 * (k - 1) * k + 1)
        cnt = np.maximum(6 * k, 1)
        self.B_r = 0.88 * k / k.max()
        self.B_th = TAU * i_in / cnt
        self.B_om = 0.9 / (0.25 + self.B_r)                     # differentielle Rotation

        # C: Archimedische Spirale r ∝ gamma_n
        self.C_rho = (g[:NP] - g[0]) / (g[NP - 1] - g[0])

        # D: Galaxie – logarithmische Spiralarme + differentielle Rotation
        arms = 3
        m = np.floor(self.h1[:NP] * arms)
        self.D_r0 = 0.95 * u ** 1.35 + 0.004
        spread = (self.h2[:NP] - 0.5) + (self.h3[:NP] - 0.5)    # ~Dreiecksverteilung
        self.D_th0 = (TAU * m / arms + np.log(self.D_r0 / 0.04 + 1) / np.tan(0.42)
                      + 0.55 * spread)
        self.D_om = 1.1 / (self.D_r0 + 0.08) ** 0.8

        # F: finale, dichte 2-armige Spirale
        m2 = np.floor(self.h2[:NP] * 2)
        self.F_r = 0.92 * u ** 1.25 + 0.003
        spreadF = (self.h3[:NP] - 0.5) + (self.h1[:NP] - 0.5)
        self.F_th0 = (np.pi * m2 + np.log(self.F_r / 0.015 + 1) / np.tan(0.2)
                      + 1.1 * spreadF * (0.3 + self.F_r))
        self.F_om = 0.5 / (self.F_r + 0.1) ** 0.6

        # Starburst-Länge je Partikel, Strahlen-Teilmenge
        self.ray_len = 0.35 + 1.15 * self.h3[:NP]
        self.ray_idx = np.arange(0, NP, max(1, NP // p.rays))

        # Ruckfreie Rotationen (Start/Stop über integrierte Geschwindigkeit)
        self.W_B = integrated(lambda t: ss(28.5, 31, t), STORY)
        self.W_C = integrated(lambda t: ss(31, 33, t), STORY)
        self.W_D = integrated(lambda t: ss(35.0, 37.5, t) * (1 - 0.85 * ss(44.5, 47, t)), STORY)
        self.W_F = integrated(lambda t: ss(48.5, 51, t), STORY)

    # ------------------------------------------------------------------------
    def _axis(self, cv: Canvas, t: float):
        a = 0.30 * ss(0, 1.2, t) * (1 - ss(25, 29, t))
        if a > 0:
            ys = np.linspace(-0.95, 0.95, 900)
            cv.polylines(np.zeros((1, 900)), ys[None], (1, 1, 1), a)
        # Nullstellen erscheinen von unten nach oben mit kurzem Aufblitzen
        dt = t - self.ax_t
        w = ss(0, 0.25, dt) * (1 + 3.0 * np.exp(-np.maximum(dt - 0.25, 0) / 0.35))
        w *= 2.2 * (1 - ss(23, 26, t))
        if w.max() > 0:
            cv.points(np.zeros_like(self.ax_y), self.ax_y, (1.0, 0.95, 0.85), w)

    def _lines(self, cv: Canvas, t: float):
        if t < 6.5 or t > 27:
            return
        p, s = self.p, self.s[None, :]
        a = self.l_anchor
        # Wachstum: gestaffelt von unten nach oben, zweite Lage etwas später
        start = 7.0 + 4.0 * (a / p.axis_points) + 0.8 * np.minimum(self.l_tier, 1)
        grow = ss(start, start + 3.0, t)[:, None]
        u = s * grow                                            # wachsender Kurvenabschnitt
        r = self.l_r[:, None] * (1 + 0.8 * u)
        wv = self.l_w[:, None]
        # Phase 2: lockere Spiralbögen, tangential nach rechts startend
        X2 = 0.45 * u + r * np.sin(wv * u)
        Y2 = self.ax_y[a][:, None] + self.l_sgn[:, None] * r * (1 - np.cos(wv * u))
        # Phase 3: konische Spirale (Projektion einer Kegelhelix, nach rechts offen)
        phi = self.l_phi[:, None] + 5 * np.pi * s + 0.5 * (t - 15)
        rho = 0.80 * s ** 1.15
        X3 = 1.55 * s + 0.22 * rho * np.cos(phi)
        Y3 = rho * np.sin(phi)
        b = ss(14.5, 19.0, t)
        X = X2 + (X3 - X2) * b
        Y = Y2 + (Y3 - Y2) * b
        # Phase 4: Kollaps auf die zentrale Achse
        c = ss(22, 25.5, t)
        X = X * (1 - c)
        # Sichtbarkeit: Lagen 0/1 ab Phase 2, übrige Kurven blenden mit dem Kegel ein
        vis = np.where(self.l_tier < 2, 1.0, b)
        depth = 1.0 + b * (0.55 + 0.45 * np.cos(phi) - 1.0)    # Tiefen-Hinweis im Kegel
        w = 0.42 * vis[:, None] * depth * (grow > 0) * (1 - ss(23, 25.5, t)) * (1 - 0.6 * c)
        hue = 0.04 + 0.32 * s + 0.08 * np.sin(self.l_phi[:, None]) + 0.15 * c
        cv.polylines(X, Y, palette(hue), w)

    def _particles(self, cv: Canvas, t: float):
        p, NP = self.p, self.p.particles
        # Wie viele Partikel sind sichtbar? (Reihenfolge = Index n = Nullstelle n)
        V = self.NL * ss(23.5, 27.0, t) + (NP - self.NL) * ss(29.0, 38.0, t)
        if V <= 0:
            return
        n = np.arange(NP)
        vis = np.clip((V - n) / 150.0, 0, 1)

        if t < 30.5:                                            # Linie -> Ringe (kartesisch)
            thB = self.B_th + self.B_om * self.W_B(t)
            Bx, By = self.B_r * np.cos(thB), self.B_r * np.sin(thB)
            a = ss(27.5, 30.5, t)
            x = self.A[:, 0] + (Bx - self.A[:, 0]) * a
            y = self.A[:, 1] + (By - self.A[:, 1]) * a
            rays = None
        else:                                                   # ab hier polar
            r, th = self.B_r.copy(), self.B_th + self.B_om * self.W_B(t)
            if t > 32.5:                                        # Ringe -> Archimedes-Spirale
                turns = 14 + 10 * ss(33, 36, t)                 # wird immer enger
                rC = 0.9 * self.C_rho
                thC = TAU * turns * self.C_rho + 0.6 * self.W_C(t)
                r, th = plerp(r, th, rC, thC, ss(32.5, 35.5, t))
            if t > 36.0:                                        # -> galaktischer Wirbel
                shrink = 1 - 0.15 * ss(38, 45, t)
                rD = self.D_r0 * shrink
                thD = self.D_th0 + self.D_om * self.W_D(t)
                r, th = plerp(r, th, rD, thD, ss(36, 39.5, t))
            k = ss(45, 47.5, t) * (1 - ss(49, 52.5, t))        # Starburst öffnet/schließt
            r_in = r * (1 - k)
            if k > 0:
                r = r + k * self.ray_len
            if t > 49.0:                                        # -> finale dichte Spirale
                thF = self.F_th0 + 0.5 * self.W_F(t) + self.F_om * self.W_F(t)
                r, th = plerp(r, th, self.F_r, thF, ss(49, 53, t))
            x, y = r * np.cos(th), r * np.sin(th)
            rays = (r_in, r, th, k) if k > 0.01 else None

        # sanftes, deterministisches Funkeln
        tw = 0.8 + 0.2 * np.sin(3.0 * t + TAU * self.h1[:NP])
        dense = 1.0 + 0.6 * ss(36, 42, t)
        cl = ss(29, 34, t)[..., None]
        col = self.col_line + (self.col - self.col_line) * cl
        wl = 0.55 + 0.45 * ss(28, 31, t)                       # Linie etwas dezenter
        cv.points(x, y, col, 0.85 * vis * tw * dense * wl)

        if rays is not None:                                    # gerade Strahlen vom Zentrum
            r_in, r_out, th, k = rays
            ri = self.ray_idx
            q = np.linspace(0, 1, 56)[None, :]
            rr = r_in[ri, None] + (r_out[ri, None] - r_in[ri, None]) * q
            X = rr * np.cos(th[ri, None]); Y = rr * np.sin(th[ri, None])
            col = np.broadcast_to(self.col[ri, None, :], X.shape + (3,))
            fade = (1 - q) ** 0.7                               # Strahl wird nach außen dunkler
            cv.polylines(X, Y, col, 0.45 * k * vis[ri, None] * fade)

    def _core(self, cv: Canvas, t: float):
        warm = (1.0, 0.92, 0.78)
        I = (1.2 * ss(36, 42, t) + 2.5 * np.exp(-((t - 46.5) / 1.2) ** 2)
             + 4.0 * ss(49, 54, t))
        cv.glow(I * 0.35, 0.10, warm)                           # breiter Halo
        cv.glow(I, 0.025 + 0.01 * ss(49, 54, t), (1, 1, 1))     # gleißender Kern

    def render(self, t: float, cv: Canvas) -> np.ndarray:
        cv.clear()
        self._axis(cv, t)
        self._lines(cv, t)
        self._particles(cv, t)
        self._core(cv, t)
        img = cv.finish(self.p.exposure)
        fade = ss(0, 0.4, t) * (1 - ss(STORY - 0.6, STORY, t))  # weiches Ein-/Ausblenden
        return img if fade >= 1 else (img * fade).astype(np.uint8)


# =============================================================================
# 5. Ausgabe: MP4 (parallel), interaktiv, PNG
# =============================================================================
_W: dict = {}  # Worker-Zustand für multiprocessing


def _worker_init(gammas, params, W, H, duration):
    _W["scene"] = ZetaScene(gammas, params)
    _W["cv"] = Canvas(W, H)
    _W["k"] = STORY / duration


def _worker_frame(args):
    i, fps = args
    return _W["scene"].render(i / fps * _W["k"], _W["cv"]).tobytes()


def write_video(gammas, params, W, H, fps, duration, out, workers, crf):
    if shutil.which("ffmpeg") is None:
        sys.exit("ffmpeg nicht gefunden – bitte installieren (für --mode video).")
    nframes = int(round(duration * fps))
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
           "-s", f"{W}x{H}", "-r", str(fps), "-i", "-", "-c:v", "libx264",
           "-preset", "slow", "-crf", str(crf), "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", out]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    t0 = time.time()
    jobs = [(i, fps) for i in range(nframes)]
    initargs = (gammas, params, W, H, duration)
    if workers > 1:
        pool = mp.get_context("fork" if os.name != "nt" else "spawn").Pool(
            workers, _worker_init, initargs)
        frames = pool.imap(_worker_frame, jobs, chunksize=2)   # Reihenfolge bleibt erhalten
    else:
        _worker_init(*initargs)
        pool, frames = None, map(_worker_frame, jobs)
    for i, fb in enumerate(frames):
        proc.stdin.write(fb)
        if i % fps == 0 or i == nframes - 1:
            el = time.time() - t0
            eta = el / (i + 1) * (nframes - i - 1)
            print(f"\rFrame {i + 1}/{nframes}  ({el:5.0f} s, ETA {eta:4.0f} s)", end="", flush=True)
    if pool:
        pool.close(); pool.join()
    proc.stdin.close(); proc.wait()
    print(f"\nVideo gespeichert: {out}")


def write_png(img: np.ndarray, path: str):
    """Minimaler PNG-Encoder (zlib), damit keine Bildbibliothek nötig ist."""
    H, W, _ = img.shape
    raw = b"".join(b"\x00" + img[y].tobytes() for y in range(H))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


def show(gammas, params, W, H, fps, duration):
    """Interaktive Anzeige. Tasten: Leertaste = Pause, ←/→ = ±2 s, Esc/Q = Ende."""
    scene, cv, k = ZetaScene(gammas, params), Canvas(W, H), STORY / duration
    try:
        import pygame
    except ImportError:
        pygame = None
    if pygame is not None:
        pygame.init()
        screen = pygame.display.set_mode((W, H))
        pygame.display.set_caption("Zeta Vortex")
        clock, t, paused = pygame.time.Clock(), 0.0, False
        while t <= duration:
            for ev in pygame.event.get():
                if ev.type == pygame.QUIT or (ev.type == pygame.KEYDOWN and ev.key in (pygame.K_ESCAPE, pygame.K_q)):
                    return
                if ev.type == pygame.KEYDOWN:
                    if ev.key == pygame.K_SPACE: paused = not paused
                    if ev.key == pygame.K_RIGHT: t = min(duration, t + 2)
                    if ev.key == pygame.K_LEFT: t = max(0.0, t - 2)
            img = scene.render(t * k, cv)
            screen.blit(pygame.surfarray.make_surface(img.swapaxes(0, 1)), (0, 0))
            pygame.display.flip()
            clock.tick(fps)
            if not paused:
                t += 1.0 / fps                               # deterministische Zeitschritte
        pygame.quit()
        return
    try:
        import matplotlib.pyplot as plt
        from matplotlib.animation import FuncAnimation
    except ImportError:
        sys.exit("Für --mode show wird pygame oder matplotlib benötigt.")
    fig = plt.figure(figsize=(W / 100, H / 100), dpi=100, facecolor="black")
    ax = fig.add_axes([0, 0, 1, 1]); ax.axis("off")
    im = ax.imshow(scene.render(0.0, cv), interpolation="bilinear")
    n = int(duration * fps)
    anim = FuncAnimation(fig, lambda i: (im.set_data(scene.render(i / fps * k, cv)), im)[1:],
                         frames=n, interval=1000 / fps, blit=True, repeat=False)
    plt.show()
    return anim


# =============================================================================
# 6. CLI
# =============================================================================
def main():
    ap = argparse.ArgumentParser(description="Zeta-Nullstellen-Animation (deterministisch).")
    ap.add_argument("--mode", choices=["video", "show", "still"], default="video")
    ap.add_argument("--out", default=None, help="Ausgabedatei (.mp4 bzw. .png)")
    ap.add_argument("--res", default="1280x720", help="Auflösung BxH, z. B. 1920x1080")
    ap.add_argument("--fps", type=int, default=30)
    ap.add_argument("--duration", type=float, default=54.0, help="Länge in Sekunden")
    ap.add_argument("--time", type=float, default=41.0, help="Zeitpunkt für --mode still")
    ap.add_argument("--particles", type=int, default=Params.particles)
    ap.add_argument("--lines", type=int, default=Params.lines)
    ap.add_argument("--exposure", type=float, default=Params.exposure)
    ap.add_argument("--workers", type=int, default=max(1, (os.cpu_count() or 1) - 1))
    ap.add_argument("--crf", type=int, default=18, help="x264-Qualität (kleiner = besser)")
    a = ap.parse_args()

    W, H = map(int, a.res.lower().split("x"))
    params = Params(particles=a.particles, lines=a.lines, exposure=a.exposure)
    params.line_points = min(params.line_points, params.particles)

    t0 = time.time()
    gammas = zeta_zeros(max(params.particles, params.lines, params.axis_points))
    print(f"{gammas.size} Zeta-Nullstellen berechnet in {time.time() - t0:.1f} s "
          f"(gamma_1 = {gammas[0]:.6f}, gamma_N = {gammas[-1]:.2f})")

    if a.mode == "video":
        write_video(gammas, params, W, H, a.fps, a.duration, a.out or "zeta_vortex.mp4",
                    a.workers, a.crf)
    elif a.mode == "still":
        img = ZetaScene(gammas, params).render(a.time * STORY / a.duration, Canvas(W, H))
        out = a.out or f"zeta_t{a.time:05.1f}.png"
        write_png(img, out)
        print(f"Bild gespeichert: {out}")
    else:
        show(gammas, params, W, H, a.fps, a.duration)


if __name__ == "__main__":
    main()
