"""Baut den Fahrer und das Heck des Bikes für die Seitenansicht am Ziel.

Alles entsteht aus diesem Skript, ohne fremde Modelle. Kleidung und Helm werden wie die Handschuhe
als weiche Körper fein berechnet und vereinfacht, Falten und Farben stecken in den Texturen
`content/textures/rider_{color,normal,arm}.jpg`. Das Heck nutzt die Farbfelder von
`cockpit_*.jpg`. Vorderrad, Lenker, Hände und Unterarme kommen weiter aus `cockpit.glb`.

Ergebnis: `content/models/rider.glb` mit den Netzen
- rear: Hinterbau, Sattel, Antrieb. Ursprung am Boden unter der Bikemitte wie im Spiel.
- torso: Becken bis Schultern in Fahrhaltung, Ursprung in der Beckenmitte.
- head: Ursprung am Halsansatz, Blick nach −Z.
- upper_arm, thigh, shin: entlang +Z, Ursprung im oberen Gelenk, +Y ist die Vorderseite.
- shoe: Ursprung im Knöchel, Spitze nach −Z.
Arme und Beine sind symmetrisch und gelten für beide Seiten.

Maße der Gelenke stehen auch in `crates/game/src/rider.rs`.

Aufruf aus mtb3d/ (etwa eine Minute, 4 GB Speicher), mit --vorschau <png> zusätzlich ein Bild:
uv run --python 3.11 --with bpy==4.2.0 --with scikit-image --with scipy --with pillow \
    tools/rider/bake_rider.py
"""

import math
import os
import sys
from pathlib import Path

import bpy  # muss vor bmesh und mathutils geladen sein

import numpy as np
from mathutils import Matrix, Quaternion, Vector
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "cockpit"))
from bake_cockpit import (  # noqa: E402
    ROOT,
    Parts,
    activate,
    bake_fabric,
    bump,
    capsule,
    noise,
    shade_corners,
    smin,
    spline,
    to_blender,
    to_srgb,
)

ATLAS = (1024, 1024)
AREAS = {
    "torso": (0, 0, 512, 512),
    "head": (512, 0, 1024, 512),
    "upper_arm": (0, 512, 256, 1024),
    "thigh": (256, 512, 512, 1024),
    "shin": (512, 512, 768, 1024),
    "shoe": (768, 512, 1024, 1024),
}

# Farben wie an Ärmeln, Handschuhen und Rahmen (sRGB).
JERSEY = (0.11, 0.35, 0.52)
JERSEY_DARK = (0.07, 0.22, 0.34)
WHITE = (0.82, 0.82, 0.8)
ORANGE = (0.86, 0.33, 0.07)
PANTS = (0.2, 0.21, 0.235)
PANTS_DARK = (0.12, 0.125, 0.14)
BLACK = (0.06, 0.06, 0.065)



def like_sleeve(rgb):
    """Farbton der Unterarme im Spiel: `cockpit.glb` trägt die Stofffarbe zusätzlich je Punkt."""
    c = np.array(rgb)
    linear = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4) ** 2
    return tuple(np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055))


CLOTH, CLOTH_DARK, CLOTH_WHITE, CLOTH_ORANGE = map(like_sleeve, (JERSEY, JERSEY_DARK, WHITE, ORANGE))

UPPER_ARM, THIGH, SHIN = 0.31, 0.43, 0.42


def paint(p, base, rough=0.92):
    return np.tile(np.array(base, float), (len(p), 1)), np.full(len(p), rough)


def blend(color, share, tint):
    share = np.clip(share, 0, 1)[:, None]
    return color * (1 - share) + np.array(tint) * share


def band(value, middle, half, soft=0.003):
    """Streifen mit weichem Rand, sonst zeigt sich das Raster der Berechnung."""
    return np.clip((half - np.abs(value - middle)) / soft + 0.5, 0, 1)


def ellipsoid(p, center, radii):
    q = (p - np.asarray(center, np.float32)) / np.asarray(radii, np.float32)
    length = np.linalg.norm(q, axis=-1)
    return (length - 1) * length / np.maximum(np.linalg.norm(q / np.asarray(radii, np.float32), axis=-1), 1e-6)


def folds(p, along, size, seed, strength):
    warp = 0.02 * noise(p, 0.07, seed)
    waves = np.sin((along + warp) * 2 * math.pi / size)
    return strength * np.sign(waves) * np.abs(waves) ** 0.7 * (0.5 + 0.5 * noise(p, 0.09, seed + 1))


# ---------------------------------------------------------------- Kleidung

CHEST = np.array([0, 0.34, -0.40])


def torso(p, details=False):
    spine = CHEST / np.linalg.norm(CHEST)
    along = p @ spine.astype(np.float32)
    pelvis, _ = capsule(p, (-0.075, -0.005, 0.0), (0.075, -0.005, 0.0), 0.112, 0.112)
    waist, _ = capsule(p, (-0.045, 0.08, -0.05), (0.045, 0.08, -0.05), 0.108, 0.108)
    ribs, _ = capsule(p, (-0.07, 0.235, -0.215), (0.07, 0.235, -0.215), 0.122, 0.122)
    chest, _ = capsule(p, (-0.10, 0.31, -0.335), (0.10, 0.31, -0.335), 0.108, 0.108)
    shoulders, _ = capsule(p, (-0.185, 0.335, -0.405), (0.185, 0.335, -0.405), 0.068, 0.068)
    neck, _ = capsule(p, (0, 0.36, -0.42), (0, 0.46, -0.475), 0.075, 0.056)
    d = smin(smin(pelvis, waist, 0.07), ribs, 0.09)
    d = smin(smin(d, chest, 0.08), shoulders, 0.06)
    d = smin(d, neck, 0.05)
    # Das Trikot fällt über den Bund, darunter ist die Hose etwas schmaler.
    hem = np.clip((along - 0.045) / 0.006, 0, 1)
    loose = bump(along, 0.12, 0.1) + 0.45 * bump(along, 0.4, 0.12) + 0.25
    d = d - 0.006 * hem - folds(p, along + 0.25 * np.abs(p[..., 0]), 0.075, 11, 0.0045) * loose
    d = d - 0.002 * noise(p, 0.03, 13)
    if not details:
        return d
    color, rough = paint(p, CLOTH)
    # Breite Streifen quer über Brust und Rücken wie am Ärmel, dunkler Rücken unten.
    slope = along - 0.35 * np.abs(p[:, 0])
    color = blend(color, np.clip((0.2 - slope) / 0.003 + 0.5, 0, 1), CLOTH_DARK)
    color = blend(color, band(slope, 0.215, 0.016), CLOTH_WHITE)
    color = blend(color, band(slope, 0.243, 0.006), CLOTH_ORANGE)
    neck = np.clip((p[:, 1] - 0.42) / 0.004, 0, 1)
    color = blend(color, neck, BLACK)
    color = blend(color, 1 - hem, PANTS)
    return d, color, rough


def helmet(p, details=False):
    """Integralhelm mit Schirm und Brille."""
    q = p.copy()
    q[..., 0] = np.abs(q[..., 0])
    shell = ellipsoid(p, (0, 0.155, 0.0), (0.118, 0.132, 0.152))
    back, _ = capsule(p, (-0.04, 0.085, 0.06), (0.04, 0.085, 0.06), 0.078, 0.078)
    shell = smin(shell, back, 0.03)
    # Kante über der Stirn und Grat in der Mitte.
    shell = shell - 0.006 * bump(p[..., 0], 0, 0.02) * (p[..., 1] > 0.19) - 0.004 * bump(q[..., 0], 0.06, 0.012) * (p[..., 1] > 0.2)
    side, _ = capsule(q, (0.092, 0.085, -0.01), (0.075, 0.052, -0.125), 0.036, 0.03)
    front, _ = capsule(q, (0.075, 0.052, -0.125), (0.0, 0.050, -0.178), 0.03, 0.031)
    bar = smin(side, front, 0.03)
    # Öffnung für die Augen.
    hole = ellipsoid(q, (0, 0.142, -0.15), (0.088, 0.052, 0.09))
    shell = np.maximum(shell, -hole)
    helmet = smin(shell, bar, 0.022)
    face = ellipsoid(p, (0, 0.14, -0.012), (0.098, 0.1, 0.1))
    lens = ellipsoid(p, (0, 0.146, -0.05), (0.088, 0.045, 0.106))
    frame = np.maximum(ellipsoid(p, (0, 0.146, -0.05), (0.09, 0.05, 0.098)), -lens - 0.004)
    # Schirm: dünne, leicht gewölbte Platte.
    v = p - np.array([0, 0.262, -0.165], np.float32)
    c, s = math.cos(0.30), math.sin(0.30)
    y, z = v[..., 1] * c + v[..., 2] * s, v[..., 2] * c - v[..., 1] * s
    y = y + 2.6 * v[..., 0] ** 2
    width = 0.098 + 0.16 * np.clip(z, -0.1, 0.1)
    visor = np.maximum(np.maximum(np.abs(y) - 0.004, np.abs(v[..., 0]) - width), np.abs(z) - 0.095) - 0.003
    visor = visor * 0.7
    slits = np.maximum(np.abs(q[..., 0] - 0.028) - 0.012, np.abs(p[..., 1] - 0.046) - 0.008)
    slits = np.maximum(slits, p[..., 2] + 0.15)
    helmet = np.maximum(helmet, -np.maximum(slits, -helmet - 0.012))
    d = np.minimum(np.minimum(smin(helmet, visor, 0.008), face), np.minimum(lens, frame))
    d = np.maximum(d, 0.012 - p[..., 1])
    if not details:
        return d
    color, rough = paint(p, WHITE, 0.32)
    x, y3, z3 = q[:, 0], p[:, 1], p[:, 2]
    # Schwung in Orange und Blau an der Seite.
    sweep = y3 - 0.135 - 0.38 * (z3 + 0.02) - 0.25 * (x - 0.1)
    color = blend(color, band(sweep, -0.012, 0.022, 0.0025), JERSEY)
    color = blend(color, band(sweep, 0.022, 0.007, 0.0025), ORANGE)
    color = blend(color, band(x, 0.0, 0.016, 0.0025) * (y3 > 0.2), JERSEY)
    chin = np.clip((0.03 - (bar - helmet)[...]) / 0.01, 0, 1) * (z3 < -0.12) * (y3 < 0.085)
    color = blend(color, chin * band(x, 0, 0.055), JERSEY_DARK)
    vent = band(x, 0.045, 0.011, 0.002) * (np.abs(z3 + 0.01) < 0.05) * (y3 > 0.24)
    color = blend(color, vent, BLACK)
    is_visor = visor < helmet
    color[is_visor] = ORANGE
    middle = is_visor & (x < 0.02)
    color[middle] = WHITE
    inside = face <= np.minimum(np.minimum(helmet, visor), np.minimum(lens, frame)) + 1e-5
    color[inside] = BLACK
    rough[inside] = 0.95
    is_frame = (frame < helmet) & (frame <= lens) & (frame < face)
    color[is_frame] = ORANGE
    is_lens = (lens < helmet) & (lens < frame) & (lens < face)
    color[is_lens] = (0.05, 0.07, 0.1)
    rough[is_lens] = 0.12
    inner = (y3 < 0.02) | (slits < 0.002)
    color[inner] = BLACK
    return d, color, rough


def upper_arm(p, details=False):
    z = p[..., 2]
    d, t = capsule(p, (0, 0, 0.0), (0, 0, UPPER_ARM), 0.066, 0.048)
    d = d - folds(p, z + 0.3 * p[..., 1], 0.06, 21, 0.0035) * (0.4 + 0.8 * bump(t, 0.95, 0.35)) - 0.0015 * noise(p, 0.025, 23)
    if not details:
        return d
    color, rough = paint(p, CLOTH)
    angle = np.arctan2(p[:, 1], p[:, 0])
    color = blend(color, band(z - 0.01 * np.sin(angle), 0.13, 0.014), CLOTH_WHITE)
    color = blend(color, band(z - 0.01 * np.sin(angle), 0.156, 0.005), CLOTH_ORANGE)
    return d, color, rough


def thigh(p, details=False):
    z = p[..., 2]
    d, t = capsule(p, (0, 0, 0.0), (0, 0, THIGH), 0.092, 0.064)
    muscle, _ = capsule(p, (0, 0.012, 0.08), (0, 0.012, 0.24), 0.085, 0.078)
    d = smin(d, muscle, 0.04)
    d = d - folds(p, z - 0.4 * p[..., 1], 0.085, 31, 0.0045) * (0.35 + bump(t, 1.0, 0.3) + 0.7 * bump(t, 0.0, 0.25)) - 0.002 * noise(p, 0.03, 33)
    if not details:
        return d
    color, rough = paint(p, PANTS)
    side = np.abs(p[:, 0]) / np.maximum(np.hypot(p[:, 0], p[:, 1]), 1e-4)
    color = blend(color, band(side, 1.0, 0.045, 0.02), ORANGE)
    color = blend(color, band(z, THIGH, 0.09, 0.006) * (p[:, 1] > -0.02), PANTS_DARK)
    return d, color, rough


def shin(p, details=False):
    z = p[..., 2]
    d, t = capsule(p, (0, 0, 0.0), (0, 0, SHIN), 0.063, 0.046)
    calf, _ = capsule(p, (0, -0.02, 0.10), (0, -0.012, 0.2), 0.05, 0.046)
    d = smin(d, calf, 0.03)
    # Knieschoner unter der Hose, vorn etwas kantig.
    pad, _ = capsule(p, (0, 0.018, 0.0), (0, 0.016, 0.1), 0.052, 0.044)
    d = smin(d, pad, 0.012)
    hem = np.clip((z - 0.375) / 0.004, 0, 1)
    d = d + 0.007 * hem - folds(p, z + 0.3 * p[..., 1], 0.05, 41, 0.0032) * (0.4 + bump(t, 0.85, 0.2)) * (1 - hem) - 0.0015 * noise(p, 0.025, 43)
    if not details:
        return d
    color, rough = paint(p, PANTS)
    side = np.abs(p[:, 0]) / np.maximum(np.hypot(p[:, 0], p[:, 1]), 1e-4)
    color = blend(color, band(side, 1.0, 0.045, 0.02) * (z > 0.1), ORANGE)
    color = blend(color, band(z, 0.02, 0.09, 0.006) * (p[:, 1] > -0.02), PANTS_DARK)
    color = blend(color, hem, WHITE)
    return d, color, rough


def shoe(p, details=False):
    y, z = p[..., 1], p[..., 2]
    ankle, _ = capsule(p, (0, 0.035, 0.01), (0, -0.03, 0.0), 0.043, 0.047)
    heel = ellipsoid(p, (0, -0.05, 0.035), (0.040, 0.05, 0.052))
    toe = ellipsoid(p, (0, -0.066, -0.115), (0.050, 0.036, 0.085))
    middle, _ = capsule(p, (0, -0.045, 0.01), (0, -0.062, -0.09), 0.043, 0.036)
    upper = smin(smin(smin(ankle, heel, 0.03), middle, 0.03), toe, 0.04)
    # Sohle: der Umriss des Schuhs, unten flach.
    outline = p.copy()
    outline[..., 1] = np.clip(y, -0.07, None)
    sole = np.maximum(ellipsoid(outline, (0, -0.066, -0.04), (0.052, 0.05, 0.165)), np.abs(y + 0.083) - 0.013)
    d = np.minimum(np.maximum(upper, -0.085 - y), sole)
    laces = bump(np.sin((z + 0.09) * 2 * math.pi / 0.018), 1, 0.4) * (np.abs(p[..., 0]) < 0.02) * (y > -0.045) * (z < -0.03) * (z > -0.10)
    d = d - 0.002 * laces
    if not details:
        return d
    color, rough = paint(p, PANTS_DARK, 0.8)
    color = blend(color, laces, WHITE)
    color = blend(color, band(z - 0.6 * y, 0.03, 0.012), ORANGE)
    below = sole < upper + 0.001
    color[below] = (0.72, 0.7, 0.66)
    color[below & (y < -0.088)] = (0.3, 0.2, 0.12)
    color = blend(color, np.clip((y - 0.01) / 0.004, 0, 1), WHITE)
    return d, color, rough


# Ausschnitt, Rasterweite, Dreiecke, größte Abweichung des leichten Netzes.
SOFT = {
    "torso": (torso, (-0.29, -0.15, -0.56), (0.29, 0.50, 0.15), 0.0028, 2600, 0.010),
    "head": (helmet, (-0.15, 0.0, -0.29), (0.15, 0.33, 0.18), 0.0018, 3600, 0.012),
    "upper_arm": (upper_arm, (-0.09, -0.09, -0.09), (0.09, 0.09, 0.38), 0.0018, 700, 0.006),
    "thigh": (thigh, (-0.12, -0.12, -0.12), (0.12, 0.13, 0.52), 0.0022, 900, 0.008),
    "shin": (shin, (-0.09, -0.1, -0.09), (0.09, 0.1, 0.48), 0.0018, 900, 0.006),
    "shoe": (shoe, (-0.075, -0.11, -0.23), (0.075, 0.09, 0.12), 0.0014, 1100, 0.005),
}


# ---------------------------------------------------------------- Heck

BOTTOM = np.array([0, 0.35, 0.04])
AXLE = np.array([0, 0.37, 0.55])
PEDAL = 0.165


def rear_parts():
    out = Parts()
    m = np.array([-1, 1, 1])
    # Tretlager, Sitzrohr, Stütze mit Klemme.
    out.tube([(-0.042, *BOTTOM[1:]), (0.042, *BOTTOM[1:])], 0.031, "paint", 24)
    out.tube([BOTTOM, (0, 0.60, 0.145), (0, 0.80, 0.215), (0, 0.815, 0.22)], [0.024, 0.02, 0.0195, 0.0195], "paint", 16)
    # Unterrohr bis ans Steuerrohr, in der Ego-Sicht ist diese Stelle verdeckt.
    out.tube([(0, 0.872, -0.452), (0, 0.845, -0.415), (0, 0.79, -0.345)], [0.022, 0.026, 0.0275], "paint", 16, oval=(1.0, 0.9))
    out.tube([(0, 0.812, 0.219), (0, 0.828, 0.225)], 0.0225, "anodized", 20)
    out.tube([(0, 0.82, 0.222), (0, 0.868, 0.24)], 0.0155, "stanchion", 16)
    # Sattel.
    v, f, n, rows = [], [], 13, 9
    for low in (0, 1):
        for i in range(n):
            t = i / (n - 1)
            z = 0.115 + 0.265 * t
            half = 0.02 + 0.05 * np.clip((t - 0.3) / 0.6, 0, 1) ** 1.3 * (1 if t < 0.97 else 0.9)
            rise = 0.9 + 0.012 * t**3 - 0.006 * math.sin(t * math.pi)
            for k in range(rows):
                w = (k - rows // 2) / (rows // 2)
                y = rise - 0.03 * abs(w) ** 2.6 - 0.012 * low * (1 - abs(w) ** 4)
                v.append((w * half, y - (0.008 if i in (0, n - 1) else 0), z))
    for low in (0, 1):
        for i in range(n - 1):
            for k in range(rows - 1):
                a = low * n * rows + i * rows + k
                q = [a, a + 1, a + rows + 1, a + rows]
                f.append(q[::-1] if low else q)
    out.add(v, f, "rubber")
    for side in (-1, 1):
        out.tube(spline([(side * 0.012, 0.878, 0.15), (side * 0.022, 0.866, 0.2), (side * 0.022, 0.866, 0.28), (side * 0.03, 0.88, 0.34)], 9),
                 0.0035, "bolt", 8)
    out.box((0, 0.868, 0.24), (0.05, 0.016, 0.04), "anodized", bevel=0.004)

    # Hinterbau: Ketten- und Sitzstreben, Wippe, Dämpfer.
    for side in (-1, 1):
        s = np.array([side, 1, 1])
        out.tube(spline([(0.035, 0.41, 0.085), (0.052, 0.425, 0.17), (0.068, 0.405, 0.36), (0.072, 0.375, 0.53)] * s, 14),
                 np.linspace(0.017, 0.012, 14), "paint", 12, oval=(0.8, 1.2))
        out.tube(spline([(0.036, 0.665, 0.15), (0.045, 0.655, 0.235), (0.066, 0.52, 0.42), (0.073, 0.385, 0.54)] * s, 14),
                 np.linspace(0.013, 0.011, 14), "paint", 12, oval=(0.8, 1.15))
        out.tube([(0.034, 0.60, 0.145) * s, (0.036, 0.665, 0.15) * s, (0.034, 0.70, 0.09) * s], [0.012, 0.016, 0.012], "anodized", 12, oval=(0.6, 1.3))
        out.tube([(0.024, 0.665, 0.15) * s, (0.046, 0.665, 0.15) * s], 0.011, "bolt", 12)
        out.tube([(0.024, 0.41, 0.085) * s, (0.048, 0.41, 0.085) * s], 0.014, "bolt", 14)
        out.tube([(0.060, *AXLE[1:]) * s, (0.084, *AXLE[1:]) * s], 0.015, "anodized", 14)
    out.tube([(-0.034, 0.70, 0.09), (0.034, 0.70, 0.09)], 0.009, "bolt", 10)
    out.tube([(0, 0.70, 0.09), (0, 0.615, 0.005)], 0.02, "anodized", 18)
    out.tube([(0, 0.63, 0.02), (0, 0.555, -0.055)], 0.011, "stanchion", 14)
    out.tube([(0, 0.575, -0.035), (0, 0.525, -0.085)], 0.017, "anodized", 18)
    out.tube([(0.03, 0.66, 0.075), (0.03, 0.60, 0.015)], 0.013, "anodized", 14)

    # Antrieb rechts: Kettenblatt, Kurbeln, Pedale, Kassette, Kette, Schaltwerk.
    ring = lambda c, r, n: [(c[0], c[1] + r * math.sin(a), c[2] + r * math.cos(a)) for a in np.linspace(0, math.tau, n, endpoint=False)]
    x = 0.052
    blade = (x, *BOTTOM[1:])
    out.tube(ring(blade, 0.062, 40), 0.0055, "anodized", 6, oval=(0.6, 1.3), up=(1, 0, 0), closed=True)
    for i in range(5):
        a = math.tau * i / 5
        out.tube([blade, (x, BOTTOM[1] + 0.06 * math.sin(a), BOTTOM[2] + 0.06 * math.cos(a))], 0.006, "anodized", 6, oval=(0.5, 1.2))
    for side, ahead in ((1, -1), (-1, 1)):
        end = BOTTOM + [side * 0.088, 0, ahead * PEDAL]
        out.tube([BOTTOM + [side * 0.07, 0, -ahead * 0.012], BOTTOM + [side * 0.074, 0, 0], end, end + [0, 0, ahead * 0.012]],
                 [0.013, 0.0175, 0.0135, 0.01], "carbon", 14, oval=(0.65, 1.1), up=(0, 1, 0))
        out.tube([BOTTOM + [side * 0.04, 0, 0], BOTTOM + [side * 0.084, 0, 0]], 0.014, "bolt", 14)
        center = end + [side * 0.062, 0, 0]
        for z in (-0.042, 0.042):
            out.box(center + [0, 0, z], (0.098, 0.017, 0.014), "paint", bevel=0.003)
        for dx in (-0.044, 0.044):
            out.box(center + [dx, 0, 0], (0.012, 0.017, 0.09), "paint", bevel=0.003)
        out.tube([end, center + [side * 0.045, 0, 0]], 0.0085, "bolt", 10)
    for i, r in enumerate(np.linspace(0.092, 0.024, 8)):
        c = (0.034 + 0.0043 * i, *AXLE[1:])
        out.tube([(c[0], *AXLE[1:]), (c[0] + 0.0022, *AXLE[1:])], r, "silver", 36)
    gear = 0.05
    out.tube([(x, BOTTOM[1] + 0.063, BOTTOM[2]), (0.047, AXLE[1] + gear, AXLE[2])], 0.0042, "bolt", 6, oval=(0.8, 1.3))
    low, high = np.array([0.047, 0.265, 0.535]), np.array([0.047, 0.315, 0.57])
    out.tube([(x, BOTTOM[1] - 0.063, BOTTOM[2]), low + [0, -0.02, 0]], 0.0042, "bolt", 6, oval=(0.8, 1.3))
    out.tube([low + [0, 0.018, 0.01], high + [0, -0.012, -0.018]], 0.0042, "bolt", 6)
    for c in (low, high):
        out.tube(ring(c, 0.017, 16), 0.005, "plastic", 6, up=(1, 0, 0), closed=True)
    out.tube([low + [0.012, 0, 0], high + [0.012, 0, 0]], 0.009, "anodized", 10, oval=(0.4, 1.4))
    out.box((0.072, 0.335, 0.575), (0.03, 0.05, 0.045), "anodized", bevel=0.008)
    # Scheibenbremse links.
    out.box((-0.058, 0.425, 0.50), (0.026, 0.05, 0.05), "anodized", bevel=0.006)
    return out


# ---------------------------------------------------------------- Ausgabe


def write_textures(baked):
    color = np.zeros((ATLAS[1], ATLAS[0], 3), np.float32)
    normal = np.zeros_like(color) + [0.5, 0.5, 1.0]
    arm = np.zeros_like(color) + [1.0, 0.9, 0.0]
    for (x0, y0, x1, y1), maps in baked:
        grain = np.random.default_rng(3).normal(0, 0.01, (y1 - y0, x1 - x0, 1))
        color[y0:y1, x0:x1] = to_srgb(maps["color"]) * (0.7 + 0.3 * maps["AO"]) + grain
        normal[y0:y1, x0:x1] = maps["NORMAL"]
        arm[y0:y1, x0:x1] = np.dstack([maps["AO"][..., 0], maps["rough"][..., 0], np.zeros((y1 - y0, x1 - x0))])
    folder = ROOT / "content/textures"
    for name, data, quality in (("color", color, 88), ("normal", normal, 88), ("arm", arm, 82)):
        picture = Image.fromarray((np.clip(data, 0, 1) * 255).round().astype(np.uint8))
        picture.save(folder / f"rider_{name}.jpg", quality=quality, subsampling=0, optimize=True)


def material(name, prefix):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    shader = n["Principled BSDF"]
    image = {}
    for kind in ("color", "normal", "arm"):
        image[kind] = n.new("ShaderNodeTexImage")
        image[kind].image = bpy.data.images.load(str(ROOT / f"content/textures/{prefix}_{kind}.jpg"))
        if kind != "color":
            image[kind].image.colorspace_settings.name = "Non-Color"
    vertex = n.new("ShaderNodeVertexColor")
    vertex.layer_name = "Color"
    mix = n.new("ShaderNodeMixRGB")
    mix.blend_type = "MULTIPLY"
    mix.inputs[0].default_value = 1
    l.new(image["color"].outputs[0], mix.inputs[1])
    l.new(vertex.outputs[0], mix.inputs[2])
    l.new(mix.outputs[0], shader.inputs["Base Color"])
    split = n.new("ShaderNodeSeparateColor")
    l.new(image["arm"].outputs[0], split.inputs[0])
    l.new(split.outputs[1], shader.inputs["Roughness"])
    l.new(split.outputs[2], shader.inputs["Metallic"])
    bend = n.new("ShaderNodeNormalMap")
    l.new(image["normal"].outputs[0], bend.inputs["Color"])
    l.new(bend.outputs[0], shader.inputs["Normal"])
    return m


def bend_joint(a, b, first, second, hint):
    """Mittleres Gelenk zwischen zwei Punkten, zeigt zur Seite `hint`."""
    a, b, hint = (np.asarray(v, float) for v in (a, b, hint))
    along = b - a
    d = min(np.linalg.norm(along), (first + second) * 0.999)
    along /= np.linalg.norm(along)
    x = (first**2 - second**2 + d**2) / (2 * d)
    side = hint - along * (hint @ along)
    side /= np.linalg.norm(side)
    return a + along * x + side * math.sqrt(max(first**2 - x**2, 0))


def preview(path, soft, rear):
    """Fahrer und Heck in Fahrhaltung, dazu das Vorderteil aus `cockpit.glb`."""
    scene = bpy.context.scene
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(ROOT / "content/models/cockpit.glb"))
    front = {o.name.split(".")[0]: o for o in set(bpy.data.objects) - before}
    bike, body = material("Bike", "cockpit"), material("Fahrer", "rider")
    turn = Matrix.Translation(to_blender((0, 0.95, -0.42))) @ Matrix.Rotation(math.radians(25), 4, "X")

    def put(source, matrix, skin):
        o = source.copy()
        o.data = source.data.copy()
        bpy.context.collection.objects.link(o)
        o.data.materials.clear()
        o.data.materials.append(skin)
        o.matrix_world = matrix
        return o

    def limb(name, a, b, front_side, stretch=1.0):
        a, b = Vector(to_blender(a)), Vector(to_blender(b))
        z = (b - a).normalized()
        y = Vector(to_blender(front_side))
        y = (y - z * y.dot(z)).normalized()
        x = y.cross(z)
        # Achsen im Spiel: X, Y, Z. In Blender liegt Z des Spiels auf −Y.
        basis = Matrix((x, -z, y)).transposed().to_4x4()
        put(soft[name], Matrix.Translation(a) @ basis, body)

    put(rear, Matrix(), bike)
    for name, o in front.items():
        if name.startswith(("arm", "open")):
            continue
        put(o, turn @ o.matrix_local, bike)
    wheel = front["wheel"]
    put(wheel, Matrix.Translation(to_blender(AXLE)), bike)
    hip = np.array([0, 1.06, 0.44])
    put(soft["torso"], Matrix.Translation(to_blender(hip)), body)
    put(soft["head"], Matrix.Translation(to_blender(hip + [0, 0.43, -0.45])), body)
    for side in (-1, 1):
        ankle = BOTTOM + [side * 0.14, 0.105, -side * PEDAL + 0.03]
        joint = hip + [side * 0.085, -0.02, -0.01]
        knee = bend_joint(joint, ankle, THIGH, SHIN, (side * 0.35, 0.2, -1))
        ahead = (knee - joint) + (knee - ankle)
        limb("thigh", joint, knee, ahead)
        limb("shin", knee, ankle, ahead)
        put(soft["shoe"], Matrix.Translation(to_blender(ankle)), body)
        arm = front["arm_r" if side > 0 else "arm_l"]
        wrist = np.array((turn @ arm.matrix_local).translation)
        wrist = np.array([wrist[0], wrist[2], -wrist[1]])
        shoulder = hip + [side * 0.19, 0.335, -0.405]
        elbow = bend_joint(shoulder, wrist, UPPER_ARM, 0.30, (side * 1.0, 0.25, 0.3))
        limb("upper_arm", shoulder, elbow, (0, 1, 0))
        rotation = Vector((0, -1, 0)).rotation_difference(Vector(to_blender(elbow - wrist)))
        put(arm, Matrix.Translation(to_blender(wrist)) @ rotation.to_matrix().to_4x4(), bike)
    for o in [*soft.values(), rear, *front.values()]:
        o.hide_render = True

    bpy.ops.mesh.primitive_plane_add(size=30)
    lens = bpy.data.cameras.new("Kamera")
    lens.angle = math.radians(42)
    camera = bpy.data.objects.new("Kamera", lens)
    bpy.context.collection.objects.link(camera)
    sun = bpy.data.objects.new("Sonne", bpy.data.lights.new("Sonne", "SUN"))
    sun.data.energy, sun.data.color, sun.data.angle = 4, (1, 0.85, 0.7), 0.02
    sun.rotation_euler = (math.radians(45), 0, math.radians(60))
    bpy.context.collection.objects.link(sun)
    scene.camera = camera
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.48, 0.55, 1)
    scene.cycles.samples = 24
    scene.view_settings.view_transform = "AgX"
    scene.render.resolution_x, scene.render.resolution_y = 1000, 800
    base = str(Path(path).resolve().with_suffix(""))
    for name, eye in (("rechts", (3.3, 1.3, -0.6)), ("vorn", (-1.8, 1.4, -2.9)), ("hinten", (-2.4, 1.6, 2.4)), ("helm", (-0.75, 1.75, -1.0))):
        eye = np.array(eye)
        camera.location = to_blender(eye)
        look = np.array([0, 1.62, -0.1] if name == "helm" else [0, 0.95, 0]) - eye
        camera.rotation_euler = Vector(to_blender(look)).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = f"{base}_{name}.png"
        bpy.ops.render.render(write_still=True)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 8
    scene.world = bpy.data.worlds.new("Himmel")

    soft, baked = {}, []
    for name, (field, low, high, step, faces, cage) in SOFT.items():
        soft[name], maps = bake_fabric(name, field, low, high, step, faces, AREAS[name], lambda v: v, 700, ATLAS, cage)
        soft[name].name = name
        # Sonst verdunkelt es die Abschattung der nächsten Teile, alle liegen am Ursprung.
        soft[name].hide_render = True
        # Die Farbe steckt schon in der Textur.
        soft[name].data.color_attributes.remove(soft[name].data.color_attributes["Farbe"])
        baked.append((AREAS[name], maps))
    write_textures(baked)
    rear = rear_parts().build("rear")
    objects = [rear, *soft.values()]
    for o in soft.values():
        o.location = (5, 0, 0)
        o.hide_render = False
    shade_corners(objects, list(soft.values()))
    for o in objects:
        o.data.materials.clear()
        activate(o)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.quads_convert_to_tris()
        bpy.ops.object.mode_set(mode="OBJECT")
        print(o.name, len(o.data.vertices), "Punkte", len(o.data.polygons), "Dreiecke")
    for o in soft.values():
        o.location = (0, 0, 0)
    path = ROOT / "content/models/rider.glb"
    activate(*objects)
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        export_materials="NONE",
        # Tangenten rechnet das Spiel beim Laden.
        export_tangents=False,
        export_vertex_color="ACTIVE",
        export_all_vertex_colors=False,
        export_animations=False,
        use_selection=True,
    )
    for file in (path, *sorted((ROOT / "content/textures").glob("rider_*.jpg"))):
        print(file.name, file.stat().st_size // 1000, "KB")
    if "--vorschau" in sys.argv:
        preview(sys.argv[sys.argv.index("--vorschau") + 1], soft, rear)


if __name__ == "__main__":
    main()
    # Blender stürzt als Modul beim Aufräumen ab, alles ist hier schon geschrieben.
    sys.stdout.flush()
    os._exit(0)
