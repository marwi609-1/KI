"""Baut Lenker, Bremsen, Gabel, Vorderrad, Handschuhe und Ärmel für die Ego-Sicht.

Alles entsteht aus diesem Skript, ohne fremde Modelle. Handschuhe und Ärmel werden als weiche
Körper sehr fein berechnet, dann vereinfacht; Falten, Nähte und Gewebe stecken danach in den
Texturen. Die übrigen Teile holen ihre Farbe aus einfarbigen Feldern derselben Texturen.

Ergebnis: `content/models/cockpit.glb` und `content/textures/cockpit_{color,normal,arm}.jpg`
(arm = Abschattung, Rauheit, Metall). Netze: front (dreht mit dem Lenker), frame (steht), lowers (federt),
wheel (rollt), arm_l und arm_r (Ursprung am Handgelenk, zeigen nach +Z), hand_l und hand_r (Faust am
Griff, Ursprung am Handgelenk), open_l und open_r (dieselben Hände mit gestreckten Fingern).

Koordinaten wie im Spiel: X rechts, Y oben, −Z vorn, Ursprung am Steuerrohr. Neigung 25°.

Aufruf aus mtb3d/ (etwa eine Minute, 4 GB Speicher), mit --vorschau <png> zusätzlich ein Bild
aus der Sicht des Fahrers, mit --offen darin die offenen Hände:
uv run --python 3.11 --with bpy==4.2.0 --with scikit-image --with scipy --with pillow \
    tools/cockpit/bake_cockpit.py
"""

import math
import os
import sys
import tempfile
from pathlib import Path

import bpy  # muss vor bmesh und mathutils geladen sein

import bmesh
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image
from scipy import ndimage
from skimage import measure

ROOT = Path(__file__).resolve().parents[2]
WORK = Path(tempfile.mkdtemp())
HEAD_ANGLE = math.radians(25)

# Textur 2048 × 1024: links der Handschuh, rechts oben der Ärmel, rechts unten die Farbfelder.
SIZE = (2048, 1024)
GLOVE_AREA = (0, 0, 1024, 1024)
SLEEVE_AREA = (1024, 0, 2048, 512)
FIELD = 128
# Name: Farbe (sRGB), Rauheit, Metall
FIELDS = {
    "carbon": ((0.035, 0.036, 0.04), 0.38, 0.0),
    "anodized": ((0.09, 0.092, 0.1), 0.42, 0.75),
    "silver": ((0.66, 0.67, 0.69), 0.3, 1.0),
    "bolt": ((0.3, 0.3, 0.31), 0.35, 1.0),
    "rubber": ((0.075, 0.073, 0.07), 0.92, 0.0),
    "paint": ((0.86, 0.33, 0.07), 0.3, 0.0),
    "stanchion": ((0.5, 0.36, 0.17), 0.2, 1.0),
    "tire": ((0.12, 0.112, 0.1), 0.96, 0.0),
    "rim": ((0.07, 0.07, 0.075), 0.45, 0.2),
    "hose": ((0.05, 0.05, 0.052), 0.55, 0.0),
    "white": ((0.8, 0.8, 0.78), 0.5, 0.0),
    "plastic": ((0.07, 0.07, 0.074), 0.6, 0.0),
}

# Lage der rechten Hand am Lenker. Links ist alles gespiegelt.
GRIP_CENTER = np.array([0.318, 0.088, -0.036])
GRIP_AXIS = np.array([0.18, 0.004, 0.024]) / np.linalg.norm([0.18, 0.004, 0.024])
HAND_ROLL = math.radians(-31)
# Richtung vom Handgelenk zum Ellbogen, waagerecht gedacht (Welt).
FOREARM = np.array([0.38, 0.27, 0.88])


def hand_frame():
    """Achsen der Hand in Lenkerkoordinaten: außen, oben, hinten."""
    x = GRIP_AXIS
    up = np.array([0, math.cos(HAND_ROLL), math.sin(HAND_ROLL)])
    y = up - x * (up @ x)
    y /= np.linalg.norm(y)
    return np.array([x, y, np.cross(x, y)])


HAND = hand_frame()


def from_hand(p):
    return np.asarray(p, float) @ HAND + GRIP_CENTER


def forearm_in_hand():
    c, s = math.cos(-HEAD_ANGLE), math.sin(-HEAD_ANGLE)
    x, y, z = FOREARM / np.linalg.norm(FOREARM)
    return HAND @ np.array([x, y * c - z * s, y * s + z * c])


# ---------------------------------------------------------------- weiche Körper


def smin(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)


def capsule(p, a, b, ra, rb):
    a, b = np.asarray(a, np.float32), np.asarray(b, np.float32)
    ab = b - a
    t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
    return np.linalg.norm(p - a - t[..., None] * ab, axis=-1) - (ra + (rb - ra) * t), t


def bump(t, center, width):
    return np.exp(-(((t - center) / width) ** 2))


# Gelenke je Finger (Grundgelenk bis Kuppe) und Radien. Der Zeigefinger liegt am Bremshebel.
FINGERS = [
    ([(-0.031, 0.029, -0.015), (-0.033, 0.020, -0.053), (-0.033, 0.007, -0.078), (-0.032, -0.012, -0.0865)],
     (0.0118, 0.0101, 0.0093, 0.0084)),
    ([(-0.0095, 0.032, -0.020), (-0.010, 0.006, -0.044), (-0.010, -0.018, -0.031), (-0.010, -0.0285, -0.009)],
     (0.0122, 0.0105, 0.0096, 0.0087)),
    ([(0.0115, 0.030, -0.017), (0.0115, 0.005, -0.041), (0.011, -0.018, -0.029), (0.010, -0.028, -0.008)],
     (0.0118, 0.0101, 0.0092, 0.0084)),
    ([(0.0315, 0.025, -0.010), (0.032, 0.003, -0.034), (0.031, -0.017, -0.025), (0.029, -0.026, -0.007)],
     (0.0109, 0.0093, 0.0085, 0.0077)),
]
THUMB = ([(-0.040, 0.015, 0.032), (-0.054, -0.009, 0.0275), (-0.055, -0.027, 0.005), (-0.051, -0.0285, -0.012)],
         (0.0135, 0.0112, 0.0102, 0.0092))
WRIST = np.array([0.006, 0.034, 0.066])


def noise(p, scale, seed):
    """Weiches Rauschen −1..1 an beliebigen Stellen."""
    grid = np.random.default_rng(seed).uniform(-1, 1, (32, 32, 32)).astype(np.float32)
    at = np.moveaxis(np.asarray(p, np.float32) / scale, -1, 0)
    return ndimage.map_coordinates(grid, at, order=1, mode="grid-wrap")


def glove(p, details=False):
    """Abstand zur Oberfläche des Handschuhs, auf Wunsch mit Farbe und Rauheit."""
    forearm = forearm_in_hand().astype(np.float32)
    palm = None
    for joints, radii in FINGERS:
        base = np.array([0.004 + joints[0][0] * 0.62, 0.034, 0.064])
        d, _ = capsule(p, base, joints[0], 0.0145, radii[0] + 0.0012)
        palm = d if palm is None else smin(palm, d, 0.009)
    thenar, _ = capsule(p, (-0.010, 0.026, 0.058), THUMB[0][0], 0.0165, 0.0145)
    palm = smin(palm, thenar, 0.012)
    heel, _ = capsule(p, (0.024, 0.024, 0.054), (0.031, 0.021, 0.012), 0.0155, 0.0125)
    palm = smin(palm, heel, 0.012)

    # Handgelenk als flache Röhre mit Bund und Klettverschluss.
    q = p - WRIST.astype(np.float32)
    along = q @ forearm
    side = np.array([1, 0, 0]) - forearm * forearm[0]
    side = (side / np.linalg.norm(side)).astype(np.float32)
    top = np.cross(forearm, side).astype(np.float32)
    top = top * np.sign(top[1])
    u, v = q @ side, q @ top
    ring = np.sqrt((u / 1.27) ** 2 + v**2)
    radius = 0.0222 + 0.0016 * np.clip((along - 0.016) / 0.004, 0, 1) - 0.0008 * bump(along, 0.017, 0.002)
    strap = (np.abs(along - 0.031) < 0.0085) & (v > -0.004)
    radius = radius + 0.0014 * strap
    wrist = np.maximum(np.maximum(ring - radius, -0.02 - along), along - 0.047)
    body = smin(palm, wrist, 0.012)

    result = body
    hits = []
    for i, (joints, radii) in enumerate([*FINGERS, THUMB]):
        chain, where = None, np.zeros(p.shape[:-1], np.float32)
        best = np.full(p.shape[:-1], 9.0, np.float32)
        for j in range(3):
            d, t = capsule(p, joints[j], joints[j + 1], radii[j], radii[j + 1])
            # Falten quer über den Gelenken.
            d = d + 0.0005 * np.cos(t * 75) * (bump(t, 0.0, 0.16) * (j > 0) + bump(t, 1.0, 0.16) * (j < 2))
            chain = d if chain is None else smin(chain, d, 0.0035)
            closer = d < best
            where[closer] = (j + t)[closer]
            best = np.minimum(best, d)
        if i < 4:
            # Gummipolster auf dem ersten Fingerglied und auf dem Knöchel.
            a, b = np.array(joints[0]), np.array(joints[1])
            axis = (b - a) / np.linalg.norm(b - a)
            out = np.array([0, 1, 0]) - axis * axis[1]
            out /= np.linalg.norm(out)
            pad_a = a + axis * 0.011 + out * radii[0] * 0.72
            pad_b = b - axis * 0.010 + out * radii[1] * 0.80
            pad, t = capsule(p, pad_a, pad_b, 0.0052, 0.0044)
            pad = pad + 0.0006 * (np.cos(t * 22) > 0.75)
            hits.append(pad - chain)
            chain = smin(chain, pad, 0.0008)
        else:
            hits.append(np.full(p.shape[:-1], 9.0, np.float32))
        result = smin(result, chain, 0.0045)
        hits[-1] = (hits[-1], chain, where)
    # Leichte Unruhe des Stoffs und Zugfalten auf dem Handrücken.
    result = result + 0.0005 * noise(p, 0.011, 1) + 0.0003 * noise(p, 0.0045, 2)
    if not details:
        return result

    base = np.array([0.2, 0.21, 0.235])
    color = np.tile(base, (len(p), 1))
    rough = np.full(len(p), 0.88)
    back = body < np.min([h[1] for h in hits], axis=0)
    # Einsatz auf dem Handrücken, Leder an der Innenseite.
    leather = (p[:, 1] < 0.019) & (p[:, 2] > -0.03) & (along < 0.0)
    color[leather] = (0.31, 0.3, 0.28)
    panel = back & (p[:, 1] > 0.036) & (np.abs(p[:, 0] - 0.002 - 0.1 * p[:, 2]) < 0.021 - 0.12 * (p[:, 2] - 0.02)) \
        & (p[:, 2] > 0.004) & (p[:, 2] < 0.048)
    color[panel] = (0.1, 0.27, 0.42)
    stripe = panel & (np.abs((p[:, 0] + p[:, 2] * 0.9 - 0.022)) < 0.0032)
    color[stripe] = (0.86, 0.33, 0.07)
    for i, (pad, chain, where) in enumerate(hits):
        near = (chain < body + 0.0015) & (chain <= np.min([h[1] for h in hits], axis=0) + 1e-5)
        tip = near & (where > 2.25)
        color[tip] = (0.31, 0.3, 0.28)
        seam = near & (np.abs(where - 2.25) < 0.05)
        color[seam] = (0.1, 0.1, 0.11)
        rubber = near & (pad < 0.0003)
        color[rubber] = (0.09, 0.092, 0.1)
        rough[rubber] = 0.5
    cuff = along > 0.014
    color[cuff] = (0.11, 0.115, 0.125)
    color[cuff & strap] = (0.16, 0.165, 0.18)
    label = strap & (np.abs(u) < 0.012) & (np.abs(along - 0.031) < 0.0045) & (v > 0)
    color[label] = (0.86, 0.33, 0.07)
    rough[label] = 0.6
    return result, color, rough


# Gestreckte Finger für den No-Hander: Richtung je Glied, Zeigefinger bis kleiner Finger, Daumen.
OPEN = [
    [(-0.24, 0.02, -1), (-0.22, -0.10, -1), (-0.20, -0.22, -1)],
    [(-0.07, 0.00, -1), (-0.06, -0.16, -1), (-0.05, -0.30, -1)],
    [(0.10, -0.02, -1), (0.09, -0.20, -1), (0.08, -0.36, -1)],
    [(0.30, -0.04, -1), (0.27, -0.22, -1), (0.24, -0.38, -1)],
    [(-0.80, -0.25, -0.55), (-0.72, -0.22, -0.70), (-0.62, -0.20, -0.80)],
]


def turn_between(a, b, hinge):
    """Drehung, die Richtung `a` nach `b` bringt. `hinge`: Querachse des Gelenks oder None."""
    a, b = (np.asarray(x, float) / np.linalg.norm(x) for x in (a, b))
    if hinge is None:
        return np.array(Vector(a).rotation_difference(Vector(b)).to_matrix())

    def frame(d):
        x = hinge - d * (hinge @ d)
        x /= np.linalg.norm(x)
        return np.array([x, d, np.cross(x, d)]).T

    return frame(b) @ frame(a).T


def open_hand(p):
    """Streckt die Finger: Jeder Punkt folgt den Gliedern, an deren Oberfläche er liegt."""
    p = np.asarray(p, float)
    near, moved = [], []
    for joints, radii in FINGERS:
        base = (0.004 + joints[0][0] * 0.62, 0.034, 0.064)
        near.append(capsule(p, base, joints[0], 0.0145, radii[0] + 0.0012)[0])
        moved.append(p)
    for a, b, ra, rb in (((-0.010, 0.026, 0.058), THUMB[0][0], 0.0165, 0.0145),
                         ((0.024, 0.024, 0.054), (0.031, 0.021, 0.012), 0.0155, 0.0125)):
        near.append(capsule(p, a, b, ra, rb)[0])
        moved.append(p)
    near.append(np.where((p - WRIST) @ forearm_in_hand() > 0, -0.01, 9.0))
    moved.append(p)
    for (joints, radii), directions in zip([*FINGERS, THUMB], OPEN):
        hinge = np.array([1.0, 0, 0]) if joints is not THUMB[0] else None
        at = np.array(joints[0], float)
        for j in range(3):
            a, b = np.array(joints[j], float), np.array(joints[j + 1], float)
            turn = turn_between(b - a, directions[j], hinge)
            near.append(capsule(p, a, b, radii[j], radii[j + 1])[0])
            moved.append((p - a) @ turn.T + at)
            at = at + turn @ (b - a)
    near = np.array(near)
    weight = np.exp(-(near - near.min(axis=0)) / 0.0016)
    weight /= weight.sum(axis=0)
    return np.einsum("sv,svk->vk", weight, np.array(moved))


SLEEVE_LENGTH = 0.33


def sleeve(p, details=False):
    """Ärmel entlang +Z, Ursprung im Handgelenk."""
    t = np.clip(p[..., 2] / SLEEVE_LENGTH, 0, 1)
    angle = np.arctan2(p[..., 1], p[..., 0])
    ring = np.sqrt((p[..., 0] / 1.12) ** 2 + (p[..., 1] + 0.004 * t) ** 2)
    radius = 0.0285 + 0.0175 * np.sin(np.clip(t * 1.25, 0, 1) * math.pi / 2) ** 1.3
    # Falten: schräge Wellen, am Bund und zum Ellbogen hin stärker.
    z = p[..., 2]
    warp = 0.012 * noise(np.stack([p[..., 0], p[..., 1], z * 0.6], -1), 0.035, 5)
    waves = np.sin((z + warp + 0.012 * np.sin(angle + 0.6)) * 2 * math.pi / 0.034)
    second = np.sin((z * 0.8 + 1.4 * warp - 0.016 * np.cos(angle - 0.4)) * 2 * math.pi / 0.052 + 1.0)
    loose = 0.35 + 0.65 * bump(t, 0.1, 0.12) + 0.6 * bump(t, 0.95, 0.4)
    patchy = 0.55 + 0.45 * noise(p, 0.045, 8)
    folds = np.sign(waves) * np.abs(waves) ** 0.7 * 0.0024 + second * 0.0028
    d = ring - radius - folds * loose * patchy - 0.0012 * noise(p, 0.02, 9)
    # Elastischer Bund.
    hem = z < 0.024
    d = np.where(hem, ring - radius - 0.0009 - 0.00035 * np.cos(angle * 46), d)
    d = np.maximum(d, 0.010 - z)
    d = np.maximum(d, z - SLEEVE_LENGTH)
    if not details:
        return d
    color = np.tile(np.array([0.11, 0.35, 0.52]), (len(p), 1))
    for middle, half, tint in ((0.115, 0.011, (0.82, 0.82, 0.8)), (0.138, 0.005, (0.86, 0.33, 0.07))):
        # Weicher Rand, sonst zeigt sich das Raster der Berechnung.
        share = np.clip((half - np.abs(z - middle - 0.02 * np.sin(angle))) / 0.0014 + 0.5, 0, 1)[:, None]
        color = color * (1 - share) + np.array(tint) * share
    color[hem] = (0.07, 0.22, 0.34)
    return d, color, np.full(len(p), 0.92)


def polygonize(field, low, high, step):
    axes = [np.arange(a, b, step, dtype=np.float32) for a, b in zip(low, high)]
    values = np.empty([len(a) for a in axes], np.float32)
    # Scheibenweise, das spart Speicher.
    for i in range(0, len(axes[0]), 24):
        part = np.stack(np.meshgrid(axes[0][i : i + 24], axes[1], axes[2], indexing="ij"), -1)
        values[i : i + 24] = field(part)
    v, f, _, _ = measure.marching_cubes(values, 0.0, spacing=(step,) * 3)
    v = v + np.array(low)
    # Flächen nach außen drehen: Dann ist das Volumen positiv.
    a, b, c = v[f[:, 0]], v[f[:, 1]], v[f[:, 2]]
    outside = np.einsum("ij,ij->i", a, np.cross(b, c)).sum() > 0
    return v, f if outside else f[:, ::-1]


# ---------------------------------------------------------------- Blender-Helfer


def to_blender(p):
    p = np.asarray(p, float)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def new_object(name, v, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(to_blender(v).tolist(), [], [list(map(int, f)) for f in faces])
    mesh.validate()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def activate(*objects):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[-1]


class Parts:
    """Sammelt die harten Teile einer Gruppe."""

    def __init__(self):
        self.v, self.f, self.field = [], [], []

    def add(self, v, faces, field):
        first = sum(len(x) for x in self.v)
        self.v.append(np.asarray(v, float))
        self.f += [[first + i for i in f] for f in faces]
        self.field += [field] * len(faces)

    def tube(self, path, radii, field, segments=16, oval=(1.0, 1.0), up=(0, 1, 0), closed=False):
        """Rohr entlang eines Pfads, Radius je Punkt."""
        path = np.asarray(path, float)
        radii = np.broadcast_to(np.asarray(radii, float), len(path))
        n = len(path)
        if closed:
            tangent = np.roll(path, -1, 0) - np.roll(path, 1, 0)
        else:
            tangent = np.gradient(path, axis=0)
        # Doppelte Stellen am Ende (scharfe Absätze) übernehmen die Richtung des Nachbarn.
        length = np.linalg.norm(tangent, axis=1, keepdims=True)
        valid = np.flatnonzero(length[:, 0] > 1e-7)
        for i in np.flatnonzero(length[:, 0] <= 1e-7):
            near = valid[np.abs(valid - i).argmin()]
            tangent[i], length[i] = tangent[near], length[near]
        tangent /= length
        a = np.linspace(0, math.tau, segments, endpoint=False)
        rings = []
        ref = np.asarray(up, float)
        for p, t, r in zip(path, tangent, radii):
            if abs(t @ ref) > 0.95:
                ref = np.array([0, 0, 1.0]) if abs(t[2]) < 0.9 else np.array([1.0, 0, 0])
            side = np.cross(t, ref)
            side /= np.linalg.norm(side)
            ref = np.cross(side, t)
            rings.append(p + r * (np.outer(np.cos(a) * oval[0], side) + np.outer(np.sin(a) * oval[1], ref)))
        faces = []
        for i in range(n if closed else n - 1):
            for k in range(segments):
                b, c = (k + 1) % segments, (i + 1) % n
                faces.append([i * segments + k, i * segments + b, c * segments + b, c * segments + k][::-1])
        if not closed:
            faces.append(list(range(segments)))
            faces.append(list(range((n - 1) * segments, n * segments))[::-1])
        # Seiten zeigen nach außen, die Reihenfolge prüft am Ende Blender.
        self.add(np.concatenate(rings), faces, field)

    def box(self, center, size, field, axes=np.eye(3), bevel=0.003):
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1)
        for vert in bm.verts:
            vert.co = Vector([c * s for c, s in zip(vert.co, size)])
        if bevel:
            bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=2, profile=0.7, affect="EDGES")
        v = np.array([x.co for x in bm.verts]) @ np.asarray(axes) + center
        self.add(v, [[x.index for x in f.verts] for f in bm.faces], field)
        bm.free()

    def mirrored(self):
        out = Parts()
        out.v = [v * [-1, 1, 1] for v in self.v]
        out.f = [f[::-1] for f in self.f]
        out.field = list(self.field)
        return out

    def extend(self, other):
        first = sum(len(x) for x in self.v)
        self.v += other.v
        self.f += [[first + i for i in f] for f in other.f]
        self.field += other.field

    def build(self, name, origin=(0, 0, 0)):
        obj = new_object(name, np.concatenate(self.v) - origin, self.f)
        mesh = obj.data
        obj.location = to_blender(origin)
        layer = mesh.uv_layers.new(name="UVMap")
        names = list(FIELDS)
        for poly, field in zip(mesh.polygons, self.field):
            i = names.index(field)
            x = SLEEVE_AREA[0] + FIELD * (i % 8) + FIELD / 2
            y = SLEEVE_AREA[3] + FIELD * (i // 8) + FIELD / 2
            for loop, vertex in zip(poly.loop_indices, poly.vertices):
                # Je Punkt eine eigene Stelle im Feld, sonst gibt es keine Tangenten.
                a, d = vertex * 2.399963, 3 + 9 * (vertex * 0.618034 % 1)
                u, v = x + d * math.cos(a), y + d * math.sin(a)
                layer.data[loop].uv = (u / SIZE[0], 1 - v / SIZE[1])
        activate(obj)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.normals_make_consistent(inside=False)
        bpy.ops.object.mode_set(mode="OBJECT")
        bpy.ops.object.shade_smooth()
        mesh.set_sharp_from_angle(angle=math.radians(38))
        return obj


def spline(points, count):
    """Weiche Kurve durch alle Punkte."""
    p = np.asarray(points, float)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for u in np.linspace(0, len(p) - 3 - 1e-9, count):
        i, t = int(u), u - int(u)
        a, b, c, d = p[i : i + 4]
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    return np.array(out)


# ---------------------------------------------------------------- Bauteile

BAR = [(0, 0.056, -0.062), (0.045, 0.056, -0.062), (0.085, 0.060, -0.0615), (0.14, 0.077, -0.0585),
       (0.19, 0.085, -0.053)]


def controls(right):
    """Griff, Bremse und Hebel einer Seite, gebaut für rechts."""
    out = Parts()
    axis = lambda x, y=0.0, z=0.0: from_hand((x, y, z))
    # Griff mit Rippen, Klemmringen und Endkappe.
    xs, rs = [], []
    for x in np.arange(-0.062, 0.064, 0.006):
        xs += [x, x + 0.0045]
        rs += [0.0166, 0.0156]
    out.tube([axis(x) for x in xs], rs, "rubber", 14)
    for x in (-0.070, 0.066):
        out.tube([axis(x), axis(x), axis(x + 0.0075), axis(x + 0.0075)], [0.0155, 0.0178, 0.0178, 0.0155], "anodized", 24)
    out.tube([axis(0.0735), axis(0.0745), axis(0.0765)], [0.0172, 0.0172, 0.0135], "plastic", 24)
    out.tube([axis(-0.066, 0.014, 0.010), axis(-0.066, 0.0165, 0.012)], 0.0028, "bolt", 8)

    # Bremse: Schelle, Ausgleichsbehälter, Hebel mit Drehpunkt.
    out.tube([axis(-0.097), axis(-0.097), axis(-0.083), axis(-0.083)], [0.0113, 0.0152, 0.0152, 0.0113], "anodized", 20)
    out.box(axis(-0.090, 0.001, -0.020), (0.013, 0.013, 0.020), "anodized", HAND, 0.002)
    out.tube([axis(-0.071, 0.001, -0.033), axis(-0.073, 0.001, -0.033), axis(-0.120, 0.004, -0.0305),
              axis(-0.128, 0.0045, -0.030), axis(-0.137, 0.005, -0.0295), axis(-0.137, 0.005, -0.0295)],
             [0.0075, 0.0098, 0.0098, 0.0085, 0.0055, 0.002], "anodized", 16, oval=(1.0, 1.18))
    out.box(axis(-0.099, 0.0135, -0.0315), (0.036, 0.003, 0.0155), "plastic", HAND, 0.0012)
    for x in (-0.085, -0.113):
        out.tube([axis(x, 0.0145, -0.0315), axis(x, 0.0158, -0.0315)], 0.0021, "bolt", 8)
    out.tube([axis(-0.077, 0.0115, -0.041), axis(-0.077, -0.0125, -0.041)], 0.0046, "bolt", 10)
    blade = spline([axis(-0.078, -0.001, -0.041), axis(-0.062, -0.003, -0.056), axis(-0.042, -0.006, -0.0675),
                    axis(-0.020, -0.007, -0.0705), axis(-0.004, -0.007, -0.0715), axis(0.004, -0.007, -0.0765)], 18)
    out.tube(blade, np.interp(np.arange(18), [0, 3, 12, 17], [0.0062, 0.0050, 0.0056, 0.0046]), "silver", 12,
             oval=(0.5, 1.15), up=HAND[1])
    # Schalthebel rechts, Hebel der Sattelstütze links: unter dem Lenker, für den Daumen.
    out.tube([axis(-0.113), axis(-0.113), axis(-0.104), axis(-0.104)], [0.0113, 0.0146, 0.0146, 0.0113], "plastic", 18)
    if right:
        out.box(axis(-0.112, -0.021, -0.006), (0.034, 0.018, 0.034), "plastic", HAND, 0.005)
        for y, z, reach in ((-0.024, 0.016, 0.034), (-0.030, 0.006, 0.030)):
            out.tube(spline([axis(-0.112, y, z - 0.012), axis(-0.100, y, z + 0.004), axis(-0.112 + reach, y, z + 0.010)], 7),
                     0.0055, "anodized", 10, oval=(1.0, 0.45), up=HAND[1])
    else:
        out.box(axis(-0.110, -0.017, 0.002), (0.018, 0.014, 0.024), "anodized", HAND, 0.003)
        out.tube(spline([axis(-0.108, -0.019, 0.010), axis(-0.094, -0.021, 0.020), axis(-0.076, -0.022, 0.023)], 7),
                 0.0065, "anodized", 10, oval=(1.0, 0.45), up=HAND[1])
    return out


def front_parts():
    out = Parts()
    # Lenker: dick an der Klemmung, zum Griff hin dünner.
    end = from_hand((0.07, 0, 0))
    half = spline([*BAR, from_hand((-0.062, 0, 0)), end], 30)
    x = half[:, 0]
    radius = np.interp(x, [0, 0.045, 0.13, 0.2, 0.4], [0.0175, 0.0175, 0.0135, 0.0111, 0.0111])
    out.tube(np.vstack([half[:0:-1] * [-1, 1, 1], half]), np.r_[radius[:0:-1], radius], "carbon", 20)
    for side in (-1, 1):
        out.tube([(side * 0.0465, 0.0565, -0.062), (side * 0.062, 0.0575, -0.0618)], 0.01765, "white", 20)

    # Vorbau: Klemmung mit Deckel und vier Schrauben, Schaft, Kappe.
    out.tube([(-0.024, 0.056, -0.062), (-0.0225, 0.056, -0.062), (0.0225, 0.056, -0.062), (0.024, 0.056, -0.062)],
             [0.0225, 0.0238, 0.0238, 0.0225], "anodized", 24)
    out.box((0, 0.056, -0.0845), (0.034, 0.041, 0.006), "anodized", bevel=0.002)
    for sx in (-1, 1):
        for sy in (-1, 1):
            out.tube([(sx * 0.0165, 0.056 + sy * 0.0185, -0.066), (sx * 0.0165, 0.056 + sy * 0.0185, -0.0895)],
                     0.0042, "anodized", 10)
            out.tube([(sx * 0.0165, 0.056 + sy * 0.0185, -0.0893), (sx * 0.0165, 0.056 + sy * 0.0185, -0.0915)],
                     0.0030, "bolt", 8)
    out.tube(spline([(0, 0.055, -0.046), (0, 0.054, -0.028), (0, 0.053, -0.006)], 6), [0.021, 0.0195, 0.019, 0.019, 0.02, 0.021],
             "anodized", 18, oval=(1.0, 0.92))
    out.tube([(0, 0.031, 0), (0, 0.032, 0), (0, 0.074, 0), (0, 0.0755, 0)], [0.0195, 0.021, 0.021, 0.0195], "anodized", 28)
    out.tube([(0, 0.0755, 0), (0, 0.079, 0), (0, 0.0802, 0)], [0.0178, 0.0178, 0.0165], "paint", 28)
    out.tube([(0, 0.080, 0), (0, 0.0815, 0)], 0.0046, "bolt", 10)
    for y in (0.044, 0.062):
        out.tube([(-0.013, y, 0.0205), (0.013, y, 0.0205)], 0.0042, "anodized", 10)
        out.tube([(0.0125, y, 0.0205), (0.0145, y, 0.0205)], 0.003, "bolt", 8)
    # Distanzringe und Steuersatz.
    for y in (0.0205, 0.0100):
        out.tube([(0, y, 0), (0, y + 0.001, 0), (0, y + 0.009, 0), (0, y + 0.010, 0)], [0.018, 0.0188, 0.0188, 0.018], "carbon", 28)
    out.tube([(0, 0.0095, 0), (0, 0.004, 0), (0, -0.002, 0)], [0.0195, 0.0255, 0.0265], "anodized", 28)

    # Gabelkrone und Standrohre.
    crown = spline([(-0.072, -0.150, -0.012), (-0.045, -0.138, -0.006), (0, -0.130, 0), (0.045, -0.138, -0.006), (0.072, -0.150, -0.012)], 15)
    out.tube(crown, np.interp(np.arange(15), [0, 3, 7, 11, 14], [0.021, 0.023, 0.028, 0.023, 0.021]), "carbon", 16, oval=(1.0, 0.85))
    for side in (-1, 1):
        x, z = side * 0.068, -0.012
        out.tube([(x, -0.124, z), (x, -0.126, z), (x, -0.166, z), (x, -0.168, z)], [0.0205, 0.0222, 0.0222, 0.0205], "carbon", 22)
        out.tube([(x, -0.1235, z), (x, -0.119, z), (x, -0.118, z)], [0.0165, 0.0165, 0.0145], "paint" if side < 0 else "anodized", 20)
        out.tube([(x, -0.166, z), (x, -0.50, z)], 0.0175, "stanchion", 22)

    right, left = controls(True), controls(False).mirrored()
    out.extend(right)
    out.extend(left)
    # Leitungen: zwei Bremsen, Schaltung und Sattelstütze, vor dem Steuerrohr gebündelt.
    m = np.array([-1, 1, 1])
    start_r, start_l = from_hand((-0.137, 0.005, -0.0295)), from_hand((-0.137, 0.005, -0.0295)) * m
    dir_r, dir_l = from_hand((-0.165, 0.007, -0.034)), from_hand((-0.165, 0.007, -0.034)) * m
    hoses = [
        ([start_r, dir_r, (0.055, 0.052, -0.128), (-0.012, 0.000, -0.122), (-0.046, -0.080, -0.060), (-0.050, -0.16, 0.012)], 0.0026),
        ([start_l, dir_l, (-0.060, 0.060, -0.122), (0.012, 0.010, -0.128), (0.062, -0.085, -0.066), (0.0925, -0.19, -0.022), (0.0935, -0.33, -0.02)], 0.0026),
        ([from_hand((-0.128, -0.021, -0.010)), from_hand((-0.155, -0.018, -0.022)), (0.075, 0.030, -0.110), (0.010, -0.018, -0.112), (-0.036, -0.082, -0.052), (-0.040, -0.16, 0.014)], 0.0022),
        ([from_hand((-0.110, -0.018, -0.010)) * m, from_hand((-0.140, -0.012, -0.030)) * m, (-0.080, 0.036, -0.106), (-0.018, -0.022, -0.108), (0.034, -0.084, -0.046), (0.038, -0.16, 0.014)], 0.0022),
    ]
    for points, r in hoses:
        out.tube(spline(points, 26), r, "hose", 6)
    for a, b in ((start_r, dir_r), (start_l, dir_l)):
        out.tube([a, a + (b - a) * 0.35], [0.0038, 0.0032], "bolt", 8)
    return out


def frame_parts():
    """Steuerrohr mit Ober- und Unterrohr, dreht sich nicht mit dem Lenker."""
    out = Parts()
    out.tube([(0, -0.002, 0), (0, -0.03, 0), (0, -0.09, 0), (0, -0.112, 0)], [0.0262, 0.0245, 0.0265, 0.0285], "paint", 24)
    tilt = lambda y, z: (0, y * math.cos(HEAD_ANGLE) + z * math.sin(HEAD_ANGLE), -y * math.sin(HEAD_ANGLE) + z * math.cos(HEAD_ANGLE))
    out.tube([tilt(-0.035, 0.0), tilt(-0.05, 0.08), tilt(-0.12, 0.35), tilt(-0.17, 0.62)], [0.022, 0.021, 0.019, 0.018], "paint", 16, oval=(1.0, 0.95))
    out.tube([tilt(-0.085, 0.03), tilt(-0.17, 0.09), tilt(-0.42, 0.30), tilt(-0.60, 0.46)], [0.024, 0.029, 0.028, 0.03], "paint", 16, oval=(1.0, 0.9))
    return out


AXLE = np.array([0, -0.64, 0])


def lower_parts():
    out = Parts()
    for side in (-1, 1):
        x, z = side * 0.068, -0.012
        out.tube([(x, -0.300, z), (x, -0.302, z), (x, -0.312, z), (x, -0.314, z)], [0.0185, 0.0232, 0.0232, 0.0215], "rubber", 20)
        out.tube([(x, -0.313, z), (x, -0.34, z), (x, -0.56, z), (x, -0.62, -0.006), (x, -0.662, 0), (x, -0.668, 0)],
                 [0.0222, 0.0222, 0.0215, 0.021, 0.019, 0.012], "paint", 20)
        out.tube([(side * 0.050, -0.64, 0), (side * 0.092, -0.64, 0)], 0.0125, "anodized", 16)
    arch = spline([(-0.068, -0.325, -0.024), (-0.060, -0.268, -0.034), (-0.030, -0.242, -0.040), (0, -0.236, -0.042),
                   (0.030, -0.242, -0.040), (0.060, -0.268, -0.034), (0.068, -0.325, -0.024)], 19)
    out.tube(arch, 0.013, "paint", 12, oval=(1.0, 0.7))
    # Bremssattel links an der Gabel.
    out.box((-0.082, -0.555, 0.03), (0.026, 0.066, 0.034), "anodized", bevel=0.005)
    # Kurzes Schutzblech.
    v, f = [], []
    n = 13
    for layer in (0.0, 0.0016):
        for i in range(n):
            a = math.radians(np.interp(i, [0, n - 1], [62, 128]))
            r = 0.392 + layer
            for k in range(7):
                w = (k - 3) / 3
                v.append((w * 0.042 * (1 - 0.35 * abs(i / (n - 1) - 0.45)), AXLE[1] + (r - 0.012 * w * w) * math.sin(a), -(r - 0.012 * w * w) * math.cos(a)))
    for layer in range(2):
        for i in range(n - 1):
            for k in range(6):
                a = layer * n * 7 + i * 7 + k
                q = [a, a + 1, a + 8, a + 7]
                f.append(q if layer else q[::-1])
    out.add(v, f, "plastic")
    return out


def wheel_parts():
    out = Parts()
    ring = lambda r, x, n: [(x, r * math.sin(a), r * math.cos(a)) for a in np.linspace(0, math.tau, n, endpoint=False)]
    out.tube(ring(0.337, 0, 72), 0.0285, "tire", 12, up=(1, 0, 0), closed=True)
    out.tube(ring(0.306, 0, 60), 0.0155, "rim", 8, oval=(1.0, 0.7), up=(1, 0, 0), closed=True)
    # Stollen: Mitte paarweise, dazu Schulter.
    count = 58
    for i in range(count):
        a = math.tau * i / count
        rows = [(-0.0085, 0.3655, 0.0125, 0.0), (0.0085, 0.3655, 0.0125, 0.0)] if i % 2 else [(0.0, 0.366, 0.021, 0.0)]
        rows += [(-0.0225, 0.3585, 0.0095, -0.62), (0.0225, 0.3585, 0.0095, 0.62)]
        for x, r, width, tilt in rows:
            radial = np.array([0, math.sin(a), math.cos(a)])
            along = np.array([0, math.cos(a), -math.sin(a)])
            normal = radial * math.cos(tilt) + np.array([1, 0, 0]) * math.sin(tilt)
            side = np.cross(normal, along)
            out.box(radial * r + [x, 0, 0], (width, 0.0085, 0.013), "tire", np.array([side, normal, along]), 0.0)
    out.tube([(-0.036, 0, 0), (-0.030, 0, 0), (-0.028, 0, 0), (0.028, 0, 0), (0.030, 0, 0), (0.036, 0, 0)],
             [0.026, 0.026, 0.014, 0.014, 0.026, 0.026], "anodized", 20)
    for i in range(28):
        side = 1 if i % 2 else -1
        a = math.tau * i / 28
        b = a + (0.42 if i % 4 < 2 else -0.42)
        out.tube([(side * 0.032, 0.024 * math.sin(b), 0.024 * math.cos(b)), (side * 0.004, 0.297 * math.sin(a), 0.297 * math.cos(a))],
                 0.0011, "silver", 4)
    # Bremsscheibe.
    v, f, n = [], [], 48
    for x in (-0.043, -0.0412):
        for r in (0.078, 0.0985):
            v += ring(r, x, n)
    for i in range(n):
        j = (i + 1) % n
        for a, b in ((0, 1), (1, 3), (3, 2), (2, 0)):
            f.append([a * n + i, a * n + j, b * n + j, b * n + i])
    out.add(v, f, "silver")
    for i in range(6):
        a = math.tau * i / 6
        out.tube([(-0.0421, 0.02 * math.sin(a + 0.6), 0.02 * math.cos(a + 0.6)), (-0.0421, 0.08 * math.sin(a), 0.08 * math.cos(a))], 0.0028, "silver", 4)
    return out


# ---------------------------------------------------------------- Texturen


def fabric_material(name, weave, strength):
    """Material des feinen Modells: Farbe aus den Punkten, Gewebe als feine Unebenheit."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    shader = n["Principled BSDF"]
    coord = n.new("ShaderNodeTexCoord")
    cells = n.new("ShaderNodeTexVoronoi")
    cells.inputs["Scale"].default_value = weave
    l.new(coord.outputs["Object"], cells.inputs["Vector"])
    height = n.new("ShaderNodeBump")
    height.inputs["Strength"].default_value = strength
    height.inputs["Distance"].default_value = 0.0006
    l.new(cells.outputs["Distance"], height.inputs["Height"])
    l.new(height.outputs["Normal"], shader.inputs["Normal"])
    return m


def bake_fabric(name, field, low, high, step, faces, area, transform, weave, atlas=SIZE, cage=0.004):
    """Feines Modell berechnen, vereinfachen, Texturen backen. Liefert das leichte Netz.

    `atlas`: Größe der ganzen Textur. `cage`: so weit weicht das leichte Netz höchstens ab.
    """
    v, f = polygonize(field, low, high, step)
    _, color, rough = field(v.astype(np.float32), details=True)
    fine = new_object(f"{name}_fine", transform(v), f)
    fine.data.shade_smooth()
    attribute = fine.data.color_attributes.new("Farbe", "FLOAT_COLOR", "POINT")
    linear = np.where(color <= 0.04045, color / 12.92, ((color + 0.055) / 1.055) ** 2.4)
    attribute.data.foreach_set("color", np.c_[linear, rough].astype(np.float32).ravel())
    fine.data.materials.append(fabric_material(name, weave, 0.35))

    light = bpy.data.objects.new(name, fine.data.copy())
    light.data.materials.clear()
    bpy.context.collection.objects.link(light)
    activate(light)
    # Erst glätten, sonst folgen die wenigen Dreiecke jeder Falte.
    smooth = light.modifiers.new("Glatt", "SMOOTH")
    smooth.factor, smooth.iterations = 0.5, 6
    modifier = light.modifiers.new("Weniger", "DECIMATE")
    modifier.ratio = faces / len(f)
    for m in ("Glatt", "Weniger"):
        bpy.ops.object.modifier_apply(modifier=m)
    light.data.shade_smooth()
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(70), island_margin=0.012, area_weight=0.6)
    bpy.ops.object.mode_set(mode="OBJECT")

    size = (area[2] - area[0], area[3] - area[1])
    target = bpy.data.materials.new(f"{name}_target")
    target.use_nodes = True
    node = target.node_tree.nodes.new("ShaderNodeTexImage")
    target.node_tree.nodes.active = node
    light.data.materials.append(target)
    result = {}
    nodes, links = fine.data.materials[0].node_tree.nodes, fine.data.materials[0].node_tree.links
    source = nodes.new("ShaderNodeVertexColor")
    source.layer_name = "Farbe"
    glow = nodes.new("ShaderNodeEmission")
    output = nodes["Material Output"]
    normal_link = output.inputs["Surface"].links[0].from_socket
    scene = bpy.context.scene
    for kind in ("NORMAL", "AO", "color", "rough"):
        image = bpy.data.images.new(f"{name}_{kind}", *size, float_buffer=True)
        image.colorspace_settings.name = "Non-Color"
        node.image = image
        if kind in ("color", "rough"):
            links.new(source.outputs["Color" if kind == "color" else "Alpha"], glow.inputs["Color"])
            links.new(glow.outputs[0], output.inputs["Surface"])
        else:
            links.new(normal_link, output.inputs["Surface"])
        scene.cycles.samples = 48 if kind == "AO" else 4
        activate(fine, light)
        bpy.ops.object.bake(type="EMIT" if kind in ("color", "rough") else kind, use_selected_to_active=True,
                            cage_extrusion=cage, max_ray_distance=3 * cage, margin=8)
        pixels = np.empty(size[0] * size[1] * 4, np.float32)
        image.pixels.foreach_get(pixels)
        result[kind] = pixels.reshape(size[1], size[0], 4)[::-1, :, :3]
    bpy.data.objects.remove(fine)
    light.data.materials.clear()
    x0, y0, x1, y1 = area
    uv = np.empty(len(light.data.loops) * 2, np.float32)
    light.data.uv_layers[0].data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    uv = np.c_[(x0 + uv[:, 0] * size[0]) / atlas[0], 1 - (y0 + (1 - uv[:, 1]) * size[1]) / atlas[1]]
    light.data.uv_layers[0].data.foreach_set("uv", uv.astype(np.float32).ravel())
    light.data.uv_layers[0].name = "UVMap"
    return light, result


def to_srgb(x):
    x = np.clip(x, 0, 1)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - 0.055)


def write_textures(baked):
    color = np.zeros((SIZE[1], SIZE[0], 3), np.float32)
    normal = np.zeros_like(color) + [0.5, 0.5, 1.0]
    arm = np.zeros_like(color) + [1.0, 0.9, 0.0]
    for (x0, y0, x1, y1), maps in baked:
        grain = np.random.default_rng(3).normal(0, 0.012, (y1 - y0, x1 - x0, 1))
        color[y0:y1, x0:x1] = to_srgb(maps["color"]) * (0.72 + 0.28 * maps["AO"]) + grain
        normal[y0:y1, x0:x1] = maps["NORMAL"]
        arm[y0:y1, x0:x1] = np.dstack([maps["AO"][..., 0], maps["rough"][..., 0], np.zeros((y1 - y0, x1 - x0))])
    for i, (rgb, rough, metal) in enumerate(FIELDS.values()):
        x, y = SLEEVE_AREA[0] + FIELD * (i % 8), SLEEVE_AREA[3] + FIELD * (i // 8)
        color[y : y + FIELD, x : x + FIELD] = rgb
        arm[y : y + FIELD, x : x + FIELD] = (1, rough, metal)
    folder = ROOT / "content/textures"
    for name, data, quality in (("color", color, 90), ("normal", normal, 92), ("arm", arm, 88)):
        picture = Image.fromarray((np.clip(data, 0, 1) * 255).round().astype(np.uint8))
        picture.save(folder / f"cockpit_{name}.jpg", quality=quality, subsampling=0, optimize=True)


def mirror(obj, name):
    """Gespiegelte Kopie als echtes Netz, mit richtig herum liegenden Flächen."""
    copy = obj.copy()
    copy.data = obj.data.copy()
    copy.name = name
    bpy.context.collection.objects.link(copy)
    copy.data.transform(Matrix.Scale(-1, 4, (1, 0, 0)))
    copy.data.flip_normals()
    copy.location.x = -obj.location.x
    return copy


def shade_corners(objects, plain):
    """Abschattung der harten Teile je Punkt, Handschuhe und Ärmel haben sie in der Textur."""
    scene = bpy.context.scene
    scene.cycles.samples = 32
    scene.world.light_settings.distance = 0.12
    for obj in objects:
        layer = obj.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
        obj.data.color_attributes.active_color = layer
        white = np.ones(len(obj.data.vertices) * 4, np.float32)
        layer.data.foreach_set("color", white)
        if obj in plain:
            continue
        if not obj.data.materials:
            obj.data.materials.append(bpy.data.materials.new("leer"))
        activate(obj)
        bpy.ops.object.bake(type="AO", target="VERTEX_COLORS")
        layer.data.foreach_get("color", white)
        value = white.reshape(-1, 4)
        value[:, :3] = 0.25 + 0.75 * value[:, :1]
        value[:, 3] = 1
        layer.data.foreach_set("color", value.ravel())
        obj.data.materials.clear()


def preview(path, objects):
    """Bild aus der Sicht des Fahrers mit den fertigen Texturen."""
    scene = bpy.context.scene
    m = bpy.data.materials.new("Vorschau")
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    shader = n["Principled BSDF"]
    image = {}
    for kind in ("color", "normal", "arm"):
        image[kind] = n.new("ShaderNodeTexImage")
        image[kind].image = bpy.data.images.load(str(ROOT / f"content/textures/cockpit_{kind}.jpg"))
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
    for o in objects:
        o.data.materials.clear()
        o.data.materials.append(m)
    lens = bpy.data.cameras.new("Kamera")
    lens.sensor_fit = "VERTICAL"
    lens.angle = math.radians(62)
    lens.clip_start = 0.05
    camera = bpy.data.objects.new("Kamera", lens)
    bpy.context.collection.objects.link(camera)
    # Welt nach Lenker: zurückdrehen und verschieben.
    c, s = math.cos(-HEAD_ANGLE), math.sin(-HEAD_ANGLE)
    turn = lambda p: np.array([p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c])
    eye = turn(np.array([0, 1.6 - 0.95, 0.2 + 0.42]))
    pitch = math.radians(-24)
    look = turn(np.array([0, math.sin(pitch), -math.cos(pitch)]))
    camera.location = to_blender(eye)
    camera.rotation_euler = Vector(to_blender(look)).to_track_quat("-Z", "Y").to_euler()
    sun = bpy.data.objects.new("Sonne", bpy.data.lights.new("Sonne", "SUN"))
    sun.data.energy, sun.data.color, sun.data.angle = 4, (1, 0.8, 0.6), 0.02
    sun.rotation_euler = Vector(to_blender(turn(np.array([0.55, 0.6, -0.5])))).to_track_quat("Z", "Y").to_euler()
    bpy.context.collection.objects.link(sun)
    scene.camera = camera
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.48, 0.55, 1)
    scene.cycles.samples = 48
    scene.cycles.use_denoising = False
    scene.view_settings.view_transform = "AgX"
    scene.render.resolution_x, scene.render.resolution_y = 1600, 900
    scene.render.filepath = str(Path(path).resolve())
    bpy.ops.render.render(write_still=True)
    # Nahaufnahme der rechten Hand.
    lens.angle = math.radians(24)
    camera.rotation_euler = Vector(to_blender(GRIP_CENTER + [-0.02, 0, 0] - eye)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(Path(path).resolve().with_suffix("")) + "_nah.png"
    bpy.ops.render.render(write_still=True)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 8
    scene.world = bpy.data.worlds.new("Himmel")

    glove_r, glove_maps = bake_fabric("glove_r", glove, (-0.075, -0.045, -0.102), (0.062, 0.075, 0.125), 0.00075,
                                      3000, GLOVE_AREA, from_hand, 900)
    arm_r, arm_maps = bake_fabric("arm_r", sleeve, (-0.075, -0.075, 0.004), (0.075, 0.075, SLEEVE_LENGTH + 0.004), 0.0012,
                                  1100, SLEEVE_AREA, lambda v: v, 1100)
    write_textures([(GLOVE_AREA, glove_maps), (SLEEVE_AREA, arm_maps)])
    wrist = from_hand(WRIST)
    open_r = glove_r.copy()
    open_r.data = glove_r.data.copy()
    open_r.name = "open_r"
    bpy.context.collection.objects.link(open_r)
    for hand, change in ((glove_r, lambda v: v), (open_r, open_hand)):
        flat = np.empty(len(hand.data.vertices) * 3, np.float32)
        hand.data.vertices.foreach_get("co", flat)
        # Blender (X rechts, Y vorn, Z oben) zurück ins Spiel, dann in die Hand.
        x, y, z = flat.reshape(-1, 3).T
        at = (np.c_[x, z, -y] - GRIP_CENTER) @ HAND.T
        x, y, z = (from_hand(change(at)) - wrist).T
        hand.data.vertices.foreach_set("co", np.c_[x, -z, y].astype(np.float32).ravel())
        hand.data.update()
        # Die Farbe steckt in der Textur, je Punkt käme sie sonst ein zweites Mal dazu.
        hand.data.color_attributes.remove(hand.data.color_attributes["Farbe"])
        hand.location = to_blender(wrist)
    glove_r.name = "hand_r"
    glove_l, open_l = mirror(glove_r, "hand_l"), mirror(open_r, "open_l")
    front = front_parts().build("front")
    lowers = lower_parts().build("lowers")
    frame = frame_parts().build("frame")
    wheel = wheel_parts().build("wheel", AXLE)
    # wheel_parts rechnet schon um die Achse herum.
    wheel.data.transform(Matrix.Translation(Vector(to_blender(AXLE))))
    arm_r.location = to_blender(wrist)
    arm_l = mirror(arm_r, "arm_l")
    fabric = [glove_l, glove_r, open_l, open_r, arm_l, arm_r]
    objects = [front, frame, lowers, wheel, *fabric]
    # Die offenen Hände schweben neben dem Griff und dürfen ihn nicht abdunkeln.
    open_l.hide_render = open_r.hide_render = True
    shade_corners(objects, fabric)
    for o in objects:
        o.data.materials.clear()
        activate(o)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.quads_convert_to_tris()
        bpy.ops.object.mode_set(mode="OBJECT")
        print(o.name, len(o.data.vertices), "Punkte", sum(len(p.vertices) - 2 for p in o.data.polygons), "Dreiecke")

    path = ROOT / "content/models/cockpit.glb"
    activate(*objects)
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        export_materials="NONE",
        # Tangenten rechnet das Spiel beim Laden, in der Datei würden sie die Größe verdreifachen.
        export_tangents=False,
        export_vertex_color="ACTIVE",
        export_all_vertex_colors=False,
        export_animations=False,
        use_selection=True,
    )
    for file in (path, *(ROOT / "content/textures").glob("cockpit_*.jpg")):
        print(file.name, file.stat().st_size // 1000, "KB")
    if "--vorschau" in sys.argv:
        # Arme nur für das Bild ausrichten, im Spiel macht das `cockpit.rs`.
        c, s = math.cos(-HEAD_ANGLE), math.sin(-HEAD_ANGLE)
        for o, side in ((arm_r, 1), (arm_l, -1)):
            x, y, z = FOREARM / np.linalg.norm(FOREARM) * [side, 1, 1]
            aim = np.array([x, y * c - z * s, y * s + z * c])
            o.rotation_mode = "QUATERNION"
            o.rotation_quaternion = Vector((0, -1, 0)).rotation_difference(Vector(to_blender(aim)))
        if "--offen" in sys.argv:
            glove_l.hide_render = glove_r.hide_render = True
            open_l.hide_render = open_r.hide_render = False
        preview(sys.argv[sys.argv.index("--vorschau") + 1], objects)


if __name__ == "__main__":
    main()
    # Blender stürzt als Modul beim Aufräumen ab, alles ist hier schon geschrieben.
    sys.stdout.flush()
    os._exit(0)
