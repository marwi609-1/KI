"""Blender-Add-on: Trails für Peer's Bike Simulator bauen und exportieren (Blender 4.2 oder neuer).

Installieren: Bearbeiten > Einstellungen > Add-ons > Pfeil oben rechts > Von Datenträger
installieren, diese Datei wählen. Danach in der 3D-Ansicht die Taste N, Reiter „MTB3D“.
Anleitung: tools/blender/README.md.

Umrechnung (Blender: X Ost, Y Nord, Z oben -> Spiel: X Ost, Y oben, Z Süd):
- Kurve: Lage, Radius (Alt+S) = Breite geteilt durch 4 m, Neigung (Strg+T) = Querneigung
- Schanzen: Lage auf der Kurve und Maße aus dem Reiter
- Gelände: von oben abgetastet, alle 2 m ein Wert, als 16-Bit-PNG

Ohne Blender testbar: python3 tools/blender/mtb3d_trail.py --selbsttest
Ohne Oberfläche:      blender -b mein.blend -P mtb3d_trail.py -- export <Ordner>
Startszene als Datei: blender -b -P mtb3d_trail.py -- szene flow <Ordner>
"""

bl_info = {
    "name": "MTB3D Trail",
    "author": "Peer's Bike Simulator",
    "version": (1, 0, 0),
    "blender": (4, 2, 0),
    "location": "3D-Ansicht > Seitenleiste (N) > MTB3D",
    "description": "Trails bauen und für das Spiel exportieren",
    "category": "Import-Export",
}

import array
import json
import math
import os
import struct
import sys
import zlib

try:
    import bpy
except ImportError:
    bpy = None

BASE_WIDTH = 4.0
"""Trailbreite in Metern bei Kurvenradius 1."""
POINT_STEP = 2.0
"""Abstand der exportierten Trailpunkte in Metern."""
CELL = 2.0
"""Abstand der Höhenwerte in Metern."""

# --- Rechnen ohne Blender -------------------------------------------------------------------


def bezier(p0, p1, p2, p3, t):
    s = 1.0 - t
    a, b, c, d = s * s * s, 3 * s * s * t, 3 * s * t * t, t * t * t
    return tuple(a * w + b * x + c * y + d * z for w, x, y, z in zip(p0, p1, p2, p3))


def sample_curve(knots, step=POINT_STEP):
    """knots: Liste von (griff_links, punkt, griff_rechts, radius, neigung).

    Liefert Punkte (x, y, z, radius, neigung) in gleichem waagerechtem Abstand.
    """
    fine = []
    for a, b in zip(knots, knots[1:]):
        count = 64
        for i in range(count + (b is knots[-1])):
            t = i / count
            x, y, z = bezier(a[1], a[2], b[0], b[1], t)
            fine.append((x, y, z, a[3] + (b[3] - a[3]) * t, a[4] + (b[4] - a[4]) * t))
    length = 0.0
    along = [0.0]
    for p, q in zip(fine, fine[1:]):
        length += math.hypot(q[0] - p[0], q[1] - p[1])
        along.append(length)
    if length < step:
        raise ValueError("Die Trailkurve ist zu kurz.")
    count = max(int(round(length / step)), 1)
    out = []
    k = 0
    for i in range(count + 1):
        s = length * i / count
        while k < len(along) - 2 and along[k + 1] < s:
            k += 1
        t = (s - along[k]) / max(along[k + 1] - along[k], 1e-9)
        out.append(tuple(a + (b - a) * t for a, b in zip(fine[k], fine[k + 1])))
    return out


def distances(points):
    """Waagerechter Weg vom Start bis zu jedem Punkt."""
    out = [0.0]
    for p, q in zip(points, points[1:]):
        out.append(out[-1] + math.hypot(q[0] - p[0], q[1] - p[1]))
    return out


def project(points, along, x, y):
    """Nächste Stelle auf dem Trail: (Weg, Abstand, Punkt, Richtung als Einheitsvektor)."""
    best = None
    for i, (p, q) in enumerate(zip(points, points[1:])):
        dx, dy = q[0] - p[0], q[1] - p[1]
        d2 = max(dx * dx + dy * dy, 1e-9)
        t = min(max(((x - p[0]) * dx + (y - p[1]) * dy) / d2, 0.0), 1.0)
        here = tuple(a + (b - a) * t for a, b in zip(p[:3], q[:3]))
        gap = math.hypot(here[0] - x, here[1] - y)
        if best is None or gap < best[1]:
            n = math.sqrt(d2 + (q[2] - p[2]) ** 2)
            best = (along[i] + t * math.sqrt(d2), gap, here, (dx / n, dy / n, (q[2] - p[2]) / n))
    return best


def analyse(points):
    """Kennzahlen: Länge, Höhenunterschied, steilste Stelle und engster Radius (je mit Weg)."""
    along = distances(points)
    span = 4
    steep, tight = (0.0, 0.0), (0.0, 1e9)
    for i in range(len(points) - span):
        run = along[i + span] - along[i]
        grade = (points[i][2] - points[i + span][2]) / run
        if grade > steep[1]:
            steep = (along[i], grade)
        a, b, c = points[i], points[i + span // 2], points[i + span]
        ax, ay, bx, by = b[0] - a[0], b[1] - a[1], c[0] - b[0], c[1] - b[1]
        turn = abs(math.atan2(ax * by - ay * bx, ax * bx + ay * by))
        if turn > 1e-6 and run / 2 / turn < tight[1]:
            tight = (along[i + span // 2], run / 2 / turn)
    return {
        "length": along[-1],
        "drop": points[0][2] - points[-1][2],
        "steep": steep,
        "tight": tight,
    }


SHAPES = {
    # Art: (Anzeige, Maße in der Reihenfolge der Datei)
    "table": ("Table", ("height", "ramp", "top", "landing")),
    "double": ("Double", ("height", "ramp", "gap", "landing")),
    "drop": ("Drop", ("height", "ramp")),
    "waves": ("Wellen", ("height", "length", "count")),
    "roots": ("Wurzeln", ("height", "length", "count")),
}

DEFAULTS = {
    "table": {"height": 1.4, "ramp": 7.0, "top": 7.0, "landing": 13.0},
    "double": {"height": 1.4, "ramp": 7.0, "gap": 5.5, "landing": 13.0},
    "drop": {"height": 1.2, "ramp": 8.0},
    "waves": {"height": 0.8, "length": 12.0, "count": 3},
    # Hier ist length das ganze Feld, nicht der Abstand.
    "roots": {"height": 0.06, "length": 20.0, "count": 16},
}


def shape_profile(kind, m):
    """Seitenansicht einer Schanze als Punkte (Weg, Höhe), wie sie im Spiel entsteht."""

    def rise(n=8):
        return [(m["ramp"] * i / n, m["height"] * (i / n) ** 2) for i in range(n + 1)]

    def fall(start, n=10):
        return [
            (start + m["landing"] * i / n, m["height"] * 0.5 * (1 + math.cos(math.pi * i / n)))
            for i in range(n + 1)
        ]

    if kind == "table":
        return rise() + fall(m["ramp"] + m["top"])
    if kind == "double":
        edge = m["ramp"]
        return rise() + [(edge, 0.0), (edge + m["gap"], 0.0)] + fall(edge + m["gap"])
    if kind == "drop":
        n = 8
        up = [(i / n, (i / n) ** 2 * (3 - 2 * i / n)) for i in range(n + 1)]
        return [(m["ramp"] * a, m["height"] * b) for a, b in up] + [(m["ramp"], 0.0)]
    if kind == "roots":
        gap = m["length"] / m["count"]
        bumps = [(gap * (i + 0.5) + d, h) for i in range(int(m["count"])) for d, h in ((-0.1, 0.0), (0.0, m["height"]), (0.1, 0.0))]
        return [(0.0, 0.0)] + bumps + [(m["length"], 0.0)]
    n = 12
    total = m["length"] * m["count"]
    steps = int(n * m["count"])
    return [
        (total * i / steps, m["height"] * 0.5 * (1 - math.cos(2 * math.pi * i / n)))
        for i in range(steps + 1)
    ]


def png16(width, height, values):
    """Graustufen-PNG mit 16 Bit. values: Zahlen 0..65535, zeilenweise von oben."""
    data = array.array("H", values)
    if sys.byteorder == "little":
        data.byteswap()
    raw = data.tobytes()
    stride = width * 2
    lines = bytearray()
    before = bytes(stride)
    for r in range(height):
        line = raw[r * stride : (r + 1) * stride]
        # Filter „Up“: Nur der Unterschied zur Zeile darüber, das verkleinert Gelände stark.
        lines.append(2)
        lines += bytes((a - b) & 255 for a, b in zip(line, before))
        before = line

    def chunk(kind, body):
        crc = zlib.crc32(kind + body)
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)

    head = struct.pack(">IIBBBBB", width, height, 16, 0, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", head)
        + chunk(b"IDAT", zlib.compress(bytes(lines), 9))
        + chunk(b"IEND", b"")
    )


def build_files(track_id, name, points, features, trees, grid, settings):
    """Stellt JSON-Text und PNG zusammen.

    points: aus sample_curve, features: Liste (Name, Weg, Art, Maße), trees: (x, y, Höhe),
    grid: (x0, y0, Spalten, Zeilen, Höhen), erste Zeile im Norden (größtes y).
    """
    x0, y_north, cols, rows, heights = grid
    low, high = min(heights), max(heights)
    if high - low < 0.5:
        high = low + 0.5
    scale = 65535.0 / (high - low)
    image = png16(cols, rows, (int(round((h - low) * scale)) for h in heights))
    desc = {
        "id": track_id,
        "display_name": name,
        "points": [
            {
                "pos": [round(x, 3), round(z, 3), round(-y, 3)],
                "width": round(radius * BASE_WIDTH, 2),
                "bank_deg": round(math.degrees(tilt), 1),
            }
            for x, y, z, radius, tilt in points
        ],
        "terrain": {
            "file": track_id + ".png",
            "cell": CELL,
            "origin": [round(x0, 3), round(-y_north, 3)],
            "min_height": round(low, 3),
            "max_height": round(high, 3),
        },
        "features": [
            {
                "name": label,
                "s": round(s, 2),
                "shape": {"type": kind, **{key: measures[key] for key in SHAPES[kind][1]}},
            }
            for label, s, kind, measures in sorted(features, key=lambda f: f[1])
        ],
        "forest": settings["forest"],
        "trees": [{"pos": [round(x, 2), round(-y, 2)], "height": round(h, 1)} for x, y, h in trees],
        "auto_berm": settings["auto_berm"],
    }
    if settings.get("sections"):
        desc["sections"] = settings["sections"]
    # Punkte je in einer Zeile: gut lesbar und im Versionsvergleich klein.
    rows_text = ",\n    ".join(json.dumps(p) for p in desc["points"])
    marker = json.dumps("@points")
    text = json.dumps({**desc, "points": "@points"}, ensure_ascii=False, indent=2)
    return text.replace(marker, "[\n    " + rows_text + "\n  ]", 1) + "\n", image


# --- Startszenen ------------------------------------------------------------------------------

TERRAIN_X = (-512.0, 512.0)
TERRAIN_Y = (-128.0, 1408.0)
TERRAIN_STEP = 4.0

SCENES = {
    # path: (Länge, Drehung in Grad, + = rechts), Beginn im Ursprung, heading = Grad rechts von Nord.
    # ease: Anteil einer Kurve, über den sie sich öffnet und schließt (0 = Kreisbogen).
    # smooth: Strecke in Metern, über die der Trail die Höhe des Hangs mittelt.
    # terrain: Gefälle, Höhe der Rücken, der Hügel und der Buckel, Geländestufen (Höhe, Abstand).
    # width: (Weg, Breite in Metern), dazwischen linear. jumps: (Name, Art, Weg, Maße).
    # trees: Slalombäume (Weg, Abstand nach rechts). forest: Bäume je 100 m, freier Streifen, Variante.
    # Zum Aufwärmen, wie ein Pumptrack: Wellen und Steilkurven im Wechsel auf offener Wiese, alles
    # rollbar. Nach dem Anrollen so flach, dass Pumpen und Treten das Tempo halten.
    "pumptrack": {
        "name": "Pumptrack",
        "heading": 68.0,
        "ease": 0.2,
        "smooth": 26.0,
        "relief": (0.8, 0.5, 0.1, 0.0, 160.0),
        "area": ((-160.0, 224.0), (-96.0, 448.0)),
        "forest": (45.0, 3.0, 5),
        "parts": [
            {
                "name": "Anrollen",
                "fall": 0.16,
                "width": 4.0,
                "trees": 0.25,
                "plants": 0.6,
                "meadow": 1.0,
                "path": [
                    (76.0, 0.0, (26.0, "Wellen 1", "waves", {"height": 0.7, "length": 10.0, "count": 4})),
                    (37.0, -136.0),
                ],
            },
            {
                "name": "Wellenfeld",
                "fall": 0.06,
                "width": 4.0,
                "trees": 0.25,
                "plants": 0.6,
                "meadow": 1.0,
                "path": [
                    (
                        68.0,
                        0.0,
                        (8.0, "Table 1", "table", {"height": 0.8, "ramp": 6.0, "top": 3.0, "landing": 11.0}),
                        (34.0, "Wellen 2", "waves", {"height": 0.7, "length": 9.0, "count": 3}),
                    ),
                    (37.0, 136.0),
                    (70.0, 0.0, (8.0, "Wellen 3", "waves", {"height": 0.8, "length": 9.0, "count": 6})),
                    (37.0, -136.0),
                    (
                        68.0,
                        0.0,
                        (8.0, "Wellen 4", "waves", {"height": 0.7, "length": 9.0, "count": 3}),
                        (42.0, "Table 2", "table", {"height": 0.8, "ramp": 6.0, "top": 3.0, "landing": 11.0}),
                    ),
                    (37.0, 136.0),
                ],
            },
            {
                "name": "Zielgerade",
                "fall": 0.08,
                "width": 4.2,
                "trees": 0.25,
                "plants": 0.6,
                "meadow": 1.0,
                "path": [
                    (64.0, 0.0, (8.0, "Wellen 5", "waves", {"height": 0.8, "length": 10.0, "count": 5})),
                    (34.0, -110.0),
                    (76.0, 0.0, (14.0, "Zieltable", "table", {"height": 1.0, "ramp": 7.5, "top": 3.5, "landing": 13.0})),
                ],
            },
        ],
    },
    "abschnitt1": {
        "name": "Abschnitt 1",
        "heading": 35.0,
        "ease": 0.0,
        "smooth": 30.0,
        "terrain": (0.2, 9.0, 3.5, 0.7, 0.0, 160.0),
        "path": [
            (92.0, 0.0),
            (36.0, -90.0),
            (104.0, 0.0),
            (32.0, 110.0),
            (112.0, 0.0),
            (32.0, -55.0),
            (46.0, 0.0),
            (26.0, -52.0),
            (74.0, 0.0),
            (40.0, 100.0),
            (56.0, 0.0),
        ],
        "width": [(0.0, 4.0)],
        "jumps": [
            ("Wellen", "waves", 40.0, {}),
            ("Table", "table", 168.0, {}),
            ("Double", "double", 306.0, {}),
            ("Drop", "drop", 432.0, {}),
        ],
        "trees": [(496.0, -1.4), (516.0, 1.4), (536.0, -1.4)],
        "forest": (45.0, 1.5, 7),
    },
    # Leicht: breit, gleichmäßiges Gefälle, weite Kurven, alles rollbar.
    "flow": {
        "name": "Flowtrail",
        "heading": 40.0,
        "ease": 0.3,
        "smooth": 60.0,
        "terrain": (0.175, 6.0, 2.5, 0.5, 0.0, 160.0),
        "path": [
            (96.0, 0.0),
            (74.0, -85.0),
            (84.0, 0.0),
            (78.0, 95.0),
            (76.0, 0.0),
            (56.0, -60.0),
            (56.0, 60.0),
            (56.0, -60.0),
            (96.0, -20.0),
            (80.0, 85.0),
            (94.0, 0.0),
            (72.0, -80.0),
            (74.0, 0.0),
            (54.0, 65.0),
            (54.0, -65.0),
            (74.0, 75.0),
            (126.0, 0.0),
        ],
        "width": [(0.0, 4.6)],
        "jumps": [
            ("Wellen oben", "waves", 42.0, {"height": 0.6, "length": 13.0, "count": 3}),
            ("Table 1", "table", 194.0, {"height": 0.9, "ramp": 7.0, "top": 4.0, "landing": 13.0}),
            ("Wellen Mitte", "waves", 344.0, {"height": 0.7, "length": 14.0, "count": 4}),
            ("Table 2", "table", 612.0, {"height": 1.1, "ramp": 8.0, "top": 5.0, "landing": 14.0}),
            ("Table 3", "table", 776.0, {"height": 1.0, "ramp": 8.0, "top": 4.0, "landing": 13.0}),
            ("Table 4", "table", 808.0, {"height": 1.0, "ramp": 8.0, "top": 4.0, "landing": 13.0}),
            ("Wellen unten", "waves", 926.0, {"height": 0.7, "length": 14.0, "count": 3}),
            ("Zieltable", "table", 1196.0, {"height": 1.3, "ramp": 9.0, "top": 6.0, "landing": 15.0}),
        ],
        "trees": [],
        "forest": (40.0, 2.0, 11),
    },
    # Anspruchsvoll: schmal, steil mit Geländestufen, enge Kehren, Lücken, Drops und Slalom.
    "steilhang": {
        "name": "Steilhang",
        "heading": -30.0,
        "ease": 0.2,
        "smooth": 24.0,
        "terrain": (0.25, 8.0, 2.8, 0.7, 2.0, 170.0),
        "path": [
            (90.0, 0.0),
            (34.0, 95.0),
            (88.0, 0.0),
            (30.0, -110.0),
            (84.0, 0.0),
            (30.0, 60.0),
            (28.0, -60.0),
            (76.0, 45.0),
            (32.0, 65.0),
            (92.0, 0.0),
            (31.0, -105.0),
            (96.0, 0.0),
            (34.0, 60.0),
            (100.0, 0.0),
            (30.0, 45.0),
            (64.0, 0.0),
            (30.0, -95.0),
            (92.0, 0.0),
            (32.0, 55.0),
            (130.0, 0.0),
        ],
        "width": [(0.0, 3.6), (60.0, 3.0)],
        "jumps": [
            ("Startdrop", "drop", 46.0, {"height": 1.0, "ramp": 7.0}),
            ("Double 1", "double", 152.0, {"height": 1.4, "ramp": 7.0, "gap": 6.0, "landing": 13.0}),
            ("Drop 1", "drop", 268.0, {"height": 1.6, "ramp": 9.0}),
            ("Kuppen", "waves", 394.0, {"height": 0.8, "length": 14.0, "count": 3}),
            ("Double 2", "double", 530.0, {"height": 1.6, "ramp": 8.0, "gap": 7.0, "landing": 14.0}),
            ("Table", "table", 648.0, {"height": 1.8, "ramp": 8.0, "top": 8.0, "landing": 15.0}),
            ("Drop 2", "drop", 1056.0, {"height": 1.8, "ramp": 10.0}),
            ("Zieldouble", "double", 1156.0, {"height": 1.7, "ramp": 8.0, "gap": 7.0, "landing": 15.0}),
        ],
        "trees": [(776.0, -1.1), (794.0, 1.1), (812.0, -1.1), (830.0, 1.1)],
        "forest": (55.0, 1.0, 23),
    },
    # Der ganze Berg am Stück, rund fünf Minuten. Jeder Teil hat einen eigenen Charakter.
    "abfahrt": {
        "name": "Große Abfahrt",
        "heading": 25.0,
        "ease": 0.25,
        "smooth": 34.0,
        "relief": (7.0, 2.6, 0.6, 1.2, 190.0),
        "area": ((-584.0, 312.0), (-128.0, 3072.0)),
        "forest": (62.0, 1.4, 31),
        "parts": [
            {
                "name": "Gipfelwiese",
                "fall": 0.21,
                "width": 5.0,
                "trees": 0.12,
                "plants": 1.0,
                "meadow": 1.0,
                "path": [
                    (100.0, 0.0, (36.0, "Startwellen", "waves", {"height": 0.6, "length": 13.0, "count": 3})),
                    (70.0, -75.0),
                    (90.0, 0.0, (30.0, "Wiesentable", "table", {"height": 0.9, "ramp": 7.0, "top": 4.0, "landing": 13.0})),
                    (84.0, 95.0),
                    (80.0, 0.0, (20.0, "Wiesenwellen", "waves", {"height": 0.7, "length": 14.0, "count": 3})),
                    (64.0, -60.0),
                    (110.0, 0.0, (36.0, "Panoramatable", "table", {"height": 1.2, "ramp": 8.0, "top": 6.0, "landing": 14.0})),
                    (70.0, 55.0),
                ],
            },
            {
                "name": "Flowkurven",
                "fall": 0.205,
                "width": 4.6,
                "trees": 0.6,
                "plants": 0.8,
                "path": [
                    (56.0, -80.0),
                    (50.0, 75.0),
                    (50.0, -75.0),
                    (54.0, 80.0),
                    (96.0, 0.0, (32.0, "Flowtable 1", "table", {"height": 1.0, "ramp": 8.0, "top": 4.0, "landing": 13.0})),
                    (60.0, -85.0),
                    (84.0, 0.0, (20.0, "Flowwellen", "waves", {"height": 0.7, "length": 14.0, "count": 3})),
                    (52.0, 80.0),
                    (46.0, -70.0),
                    (46.0, 70.0),
                    (60.0, -75.0),
                    (100.0, 0.0, (36.0, "Flowtable 2", "table", {"height": 1.1, "ramp": 8.0, "top": 5.0, "landing": 14.0})),
                    (60.0, 85.0),
                ],
            },
            {
                "name": "Tannendickicht",
                "fall": 0.24,
                "width": 3.2,
                "trees": 1.0,
                "plants": 0.55,
                "path": [
                    (74.0, 0.0, (38.0, "Walddrop", "drop", {"height": 1.0, "ramp": 7.0})),
                    (38.0, -100.0),
                    (70.0, 0.0, (17.0, "Kuppen", "waves", {"height": 0.7, "length": 13.0, "count": 3})),
                    (39.0, 105.0),
                    (90.0, 15.0),
                    (41.0, -110.0),
                    (80.0, 0.0, (38.0, "Stufe", "drop", {"height": 1.3, "ramp": 8.0})),
                    (28.0, 50.0),
                    (28.0, -55.0),
                    (66.0, 0.0, (24.0, "Waldtable", "table", {"height": 1.2, "ramp": 7.0, "top": 5.0, "landing": 13.0})),
                    (36.0, 95.0),
                    (64.0, 0.0),
                    (32.0, -75.0),
                ],
                "slalom": [(244.0, -1.2), (262.0, 1.2), (280.0, -1.2), (298.0, 1.2)],
            },
            {
                "name": "Sprunglinie",
                "fall": 0.205,
                "width": 4.8,
                "trees": 0.5,
                "plants": 0.8,
                "meadow": 0.4,
                "path": [
                    (60.0, 25.0),
                    (
                        200.0,
                        0.0,
                        (20.0, "Sprung 1", "table", {"height": 1.2, "ramp": 8.0, "top": 6.0, "landing": 14.0}),
                        (82.0, "Sprung 2", "table", {"height": 1.4, "ramp": 8.0, "top": 7.0, "landing": 15.0}),
                        (146.0, "Sprung 3", "double", {"height": 1.3, "ramp": 8.0, "gap": 5.0, "landing": 14.0}),
                    ),
                    (70.0, -60.0),
                    (
                        160.0,
                        0.0,
                        (44.0, "Sprung 4", "double", {"height": 1.3, "ramp": 8.0, "gap": 4.5, "landing": 15.0}),
                        (100.0, "Sprung 5", "table", {"height": 1.6, "ramp": 9.0, "top": 8.0, "landing": 16.0}),
                    ),
                    (74.0, 100.0),
                    (
                        140.0,
                        0.0,
                        (14.0, "Pumpwellen", "waves", {"height": 0.8, "length": 14.0, "count": 3}),
                        (92.0, "Sprung 6", "table", {"height": 1.7, "ramp": 9.0, "top": 8.0, "landing": 16.0}),
                    ),
                ],
            },
            {
                "name": "Zielhang",
                "fall": 0.265,
                "width": 4.2,
                "trees": 0.75,
                "plants": 0.8,
                "path": [
                    (66.0, -90.0),
                    (80.0, 0.0, (40.0, "Hangdrop", "drop", {"height": 1.5, "ramp": 9.0})),
                    (50.0, 95.0),
                    (94.0, 0.0, (48.0, "Hangdouble", "double", {"height": 1.4, "ramp": 8.0, "gap": 5.0, "landing": 15.0})),
                    (46.0, -100.0),
                    (84.0, 0.0, (42.0, "Steilstufe", "drop", {"height": 1.7, "ramp": 10.0})),
                    (60.0, 85.0),
                    (70.0, -35.0),
                    (
                        194.0,
                        0.0,
                        (24.0, "Zielwellen", "waves", {"height": 0.8, "length": 14.0, "count": 3}),
                        (112.0, "Zielsprung", "table", {"height": 2.0, "ramp": 10.0, "top": 10.0, "landing": 18.0}),
                    ),
                ],
            },
        ],
    },
    # Sehr schwer: schmal und steil, Schanzen bis 4 m Höhe und Lücken bis 12 m.
    "luftlinie": {
        "name": "Luftlinie",
        "heading": 20.0,
        "ease": 0.2,
        "smooth": 30.0,
        "relief": (6.0, 2.4, 0.5, 1.2, 190.0),
        "area": ((-512.0, 512.0), (-128.0, 2432.0)),
        "forest": (58.0, 1.2, 47),
        "parts": [
            {
                "name": "Abflug",
                "fall": 0.25,
                "width": 4.0,
                "trees": 0.5,
                "plants": 0.8,
                "meadow": 0.6,
                "path": [
                    (
                        166.0,
                        0.0,
                        (42.0, "Weckruf", "table", {"height": 2.0, "ramp": 10.0, "top": 7.0, "landing": 18.0}),
                        (104.0, "Rampe", "table", {"height": 2.6, "ramp": 11.0, "top": 9.0, "landing": 20.0}),
                    ),
                    (44.0, -65.0),
                    (112.0, 0.0, (44.0, "Erste Lücke", "double", {"height": 2.4, "ramp": 10.0, "gap": 8.0, "landing": 20.0})),
                    (46.0, 90.0),
                ],
            },
            {
                "name": "Schlucht",
                "fall": 0.36,
                "width": 2.8,
                "trees": 1.0,
                "plants": 0.55,
                "path": [
                    (82.0, 0.0, (34.0, "Klippe 1", "drop", {"height": 2.0, "ramp": 11.0})),
                    (30.0, -95.0),
                    (78.0, 0.0, (32.0, "Klippe 2", "drop", {"height": 2.3, "ramp": 11.0})),
                    (30.0, 100.0),
                    (66.0, 0.0, (12.0, "Kanten", "waves", {"height": 1.0, "length": 15.0, "count": 3})),
                    (28.0, -60.0),
                    (28.0, 60.0),
                    (76.0, 0.0),
                    (30.0, -100.0),
                    (84.0, 0.0, (34.0, "Klippe 3", "drop", {"height": 2.7, "ramp": 12.0})),
                    (36.0, 70.0),
                ],
            },
            {
                "name": "Flugschneise",
                "fall": 0.27,
                "width": 4.4,
                "trees": 0.4,
                "plants": 0.8,
                "meadow": 0.5,
                "path": [
                    (
                        290.0,
                        0.0,
                        (40.0, "Flug 1", "double", {"height": 2.8, "ramp": 11.0, "gap": 9.0, "landing": 24.0}),
                        (120.0, "Flug 2", "table", {"height": 3.2, "ramp": 12.0, "top": 11.0, "landing": 26.0}),
                        (208.0, "Flug 3", "double", {"height": 3.0, "ramp": 11.0, "gap": 10.0, "landing": 26.0}),
                    ),
                    (62.0, -50.0),
                    (
                        216.0,
                        0.0,
                        (44.0, "Flug 4", "double", {"height": 3.2, "ramp": 12.0, "gap": 10.0, "landing": 27.0}),
                        (131.0, "Flug 5", "table", {"height": 3.4, "ramp": 12.5, "top": 12.0, "landing": 28.0}),
                    ),
                    (60.0, 70.0),
                ],
            },
            {
                "name": "Steilwand",
                "fall": 0.36,
                "width": 3.0,
                "trees": 0.85,
                "plants": 0.6,
                "path": [
                    (110.0, 0.0, (40.0, "Wandlücke", "double", {"height": 2.3, "ramp": 10.0, "gap": 8.0, "landing": 23.0})),
                    (31.0, -90.0),
                    (88.0, 0.0, (34.0, "Klippe 4", "drop", {"height": 3.0, "ramp": 13.0})),
                    (32.0, 95.0),
                    (30.0, -55.0),
                    (76.0, 0.0, (16.0, "Buckel", "waves", {"height": 0.9, "length": 18.0, "count": 3})),
                    (30.0, 45.0),
                    (104.0, 0.0, (40.0, "Schluchtsprung", "double", {"height": 2.6, "ramp": 11.0, "gap": 9.0, "landing": 22.0})),
                    (34.0, -85.0),
                ],
            },
            {
                "name": "Finale",
                "fall": 0.27,
                "width": 4.6,
                "trees": 0.5,
                "plants": 0.8,
                "meadow": 0.3,
                "path": [
                    (50.0, 40.0),
                    (96.0, 0.0, (38.0, "Letzte Klippe", "drop", {"height": 2.6, "ramp": 12.0})),
                    (54.0, 30.0),
                    (
                        250.0,
                        0.0,
                        (42.0, "Große Lücke", "double", {"height": 3.4, "ramp": 12.5, "gap": 11.0, "landing": 28.0}),
                        (138.0, "Riesentable", "table", {"height": 4.0, "ramp": 14.0, "top": 13.0, "landing": 34.0}),
                    ),
                ],
            },
        ],
    },
    # Eine Rennabfahrt: schnell und steil, mit Wurzelfeldern, Felsstufen und wenigen großen Sprüngen.
    "talschuss": {
        "name": "Talschuss",
        "heading": 35.0,
        "ease": 0.2,
        "smooth": 28.0,
        "relief": (5.0, 2.2, 0.5, 1.0, 180.0),
        "area": ((-256.0, 384.0), (-96.0, 1376.0)),
        "forest": (56.0, 1.2, 71),
        "parts": [
            {
                "name": "Startschuss",
                "fall": 0.27,
                "width": 4.0,
                "trees": 0.5,
                "plants": 0.8,
                "meadow": 0.6,
                "path": [
                    (104.0, 0.0, (42.0, "Startsprung", "table", {"height": 1.6, "ramp": 9.0, "top": 6.0, "landing": 16.0})),
                    (50.0, -55.0),
                    (60.0, 0.0, (12.0, "Wurzelfeld 1", "roots", {"height": 0.06, "length": 42.0, "count": 34})),
                    (44.0, 80.0),
                ],
            },
            {
                "name": "Wurzelwald",
                "fall": 0.33,
                "width": 2.9,
                "trees": 1.0,
                "plants": 0.55,
                "path": [
                    (76.0, 0.0, (30.0, "Stufe 1", "drop", {"height": 1.6, "ramp": 10.0})),
                    (31.0, -95.0),
                    (58.0, 0.0, (6.0, "Wurzelfeld 2", "roots", {"height": 0.07, "length": 48.0, "count": 42})),
                    (29.0, 60.0),
                    (29.0, -60.0),
                    (76.0, 0.0, (30.0, "Stufe 2", "drop", {"height": 2.0, "ramp": 11.0})),
                    (32.0, 100.0),
                    (
                        70.0,
                        0.0,
                        (2.0, "Wurzelfeld 3", "roots", {"height": 0.07, "length": 22.0, "count": 18}),
                        (28.0, "Stufe 3", "drop", {"height": 1.8, "ramp": 10.0}),
                    ),
                    (34.0, -80.0),
                ],
            },
            {
                "name": "Forststraße",
                "fall": 0.28,
                "width": 3.6,
                "trees": 0.7,
                "plants": 0.7,
                "meadow": 0.2,
                "path": [
                    (108.0, 0.0, (40.0, "Straßensprung", "double", {"height": 2.4, "ramp": 10.0, "gap": 7.0, "landing": 20.0})),
                    (58.0, 60.0),
                    (96.0, 0.0, (36.0, "Wegtable", "table", {"height": 2.2, "ramp": 10.0, "top": 8.0, "landing": 19.0})),
                    (40.0, -70.0),
                    (60.0, 0.0, (8.0, "Kuppen", "waves", {"height": 0.8, "length": 15.0, "count": 3})),
                ],
            },
            {
                "name": "Zielhang",
                "fall": 0.33,
                "width": 4.4,
                "trees": 0.5,
                "plants": 0.8,
                "meadow": 0.4,
                "path": [
                    (54.0, 45.0),
                    (112.0, 0.0, (44.0, "Letzte Stufe", "drop", {"height": 2.4, "ramp": 12.0})),
                    (48.0, -50.0),
                    (
                        231.0,
                        0.0,
                        (42.0, "Talsprung", "double", {"height": 2.6, "ramp": 11.0, "gap": 8.0, "landing": 23.0}),
                        (128.0, "Zielsprung", "table", {"height": 3.0, "ramp": 12.0, "top": 10.0, "landing": 27.0}),
                    ),
                ],
            },
        ],
    },
}


def drop_until(y, fall):
    """Höhenverlust bis y. fall: ein Gefälle oder eine Liste (y, Gefälle), dazwischen linear."""
    if not isinstance(fall, list):
        return fall * y
    if y <= fall[0][0]:
        return fall[0][1] * (y - fall[0][0])
    total = 0.0
    for (y0, f0), (y1, f1) in zip(fall, fall[1:]):
        end = min(y, y1)
        here = f0 + (f1 - f0) * (end - y0) / (y1 - y0)
        total += (end - y0) * (f0 + here) / 2
        if y <= y1:
            return total
    return total + fall[-1][1] * (y - fall[-1][0])


def terrain_height(x, y, shape=SCENES["abschnitt1"]["terrain"]):
    """Berghang: fällt nach Norden, mit Rücken, Mulden, kleinen Buckeln und Stufen."""
    fall, ridges, hills, bumps, terrace, spacing = shape
    height = 340.0 - drop_until(y, fall)
    height += ridges * math.sin(x * 0.0125 + 0.6) * math.cos(y * 0.0065)
    height += hills * math.sin(x * 0.031 + y * 0.012) * math.sin(y * 0.027 + 1.3)
    height += bumps * math.sin(x * 0.11 + 0.4) * math.sin(y * 0.093 + 2.0)
    return height + terrace * math.sin(math.tau * (y + 0.15 * x) / spacing)


def turn_done(t, ease):
    """Anteil der Drehung nach dem Anteil t einer Kurve. Am Anfang und Ende dreht sie sanfter."""
    if ease <= 0.0:
        return t
    top = 1.0 / (1.0 - ease)
    if t < ease:
        return top * t * t / (2.0 * ease)
    if t > 1.0 - ease:
        return 1.0 - top * (1.0 - t) ** 2 / (2.0 * ease)
    return top * (t - ease / 2.0)


def join_parts(spec):
    """Setzt eine Szene aus mehreren Trailteilen zusammen.

    parts: je Teil Name, Gefälle des Hangs, Breite, Anteil von Bäumen und Gras am dichtesten Teil,
    meadow (Boden: 0 = Wald, 1 = Wiese),
    path mit (Länge, Drehung, Schanzen ...) und slalom mit (Weg im Teil, Abstand nach rechts).
    Eine Schanze steht als (Weg ab Beginn des Stücks, Name, Art, Maße) bei ihrem Stück.
    """
    path, jumps, trees, sections, begins = [], [], [], [], []
    s = 0.0
    for part in spec["parts"]:
        begins.append((s, len(path)))
        sections.append({"name": part["name"], "s": s, "trees": part["trees"], "plants": part["plants"]})
        if "meadow" in part:
            sections[-1]["meadow"] = part["meadow"]
        trees += [(s + at, side) for at, side in part.get("slalom", [])]
        for length, turn, *features in part["path"]:
            path.append((length, turn))
            jumps += [(name, kind, s + at, measures) for at, name, kind, measures in features]
            s += length
    spec.update(path=path, jumps=jumps, trees=trees, sections=sections)
    # Breite und Gefälle wechseln weich zwischen den Teilen.
    line, _ = trail_line(spec)
    widths, falls = [], []
    for (s, _), part in zip(begins, spec["parts"]):
        y = line[min(int(s), len(line) - 1)][1]
        for marks, value, at, blend in ((widths, part["width"], s, 15.0), (falls, part["fall"], y, 40.0)):
            if marks:
                marks += [(at - blend, marks[-1][1]), (at + blend, value)]
            else:
                marks.append((at, value))
    spec["width"] = widths
    spec["terrain"] = (falls, *spec["relief"])


def trail_line(spec):
    """Verlauf einer Szene von oben: alle Meter ein Punkt, dazu die Nummern der Kurvenpunkte."""
    x, y, heading = 0.0, 0.0, math.radians(spec["heading"])
    line = [(x, y)]
    marks = [0]
    for length, turn in spec["path"]:
        steps = int(length)
        begin = heading
        for i in range(steps):
            here = begin + math.radians(turn) * turn_done((i + 0.5) / steps, spec["ease"])
            x += math.sin(here) * length / steps
            y += math.cos(here) * length / steps
            line.append((x, y))
        heading = begin + math.radians(turn)
        # Zwischenpunkte: Geraden grob, Kurven alle rund 10 m.
        parts = max(1, round(length / (10.0 if turn else 26.0)))
        first = len(line) - 1 - steps
        marks += [first + round(steps * (i + 1) / parts) for i in range(parts)]
    return line, marks


def start_points(track_id="abschnitt1"):
    """Kurvenpunkte einer Startszene: alle 20 bis 30 m, in Kurven dichter."""
    spec = SCENES[track_id]
    line, marks = trail_line(spec)
    # Höhe: dem Hang folgen, aber geglättet, damit der Trail nicht holpert.
    raw = [terrain_height(px, py, spec["terrain"]) for px, py in line]
    half = int(spec["smooth"] / 2)
    smooth = []
    for i in range(len(raw)):
        # Zu den Enden hin schmaler, aber immer symmetrisch, sonst knickt dort das Gefälle.
        reach = min(half, i, len(raw) - 1 - i) if spec["ease"] else half
        a, b = max(0, i - reach), min(len(raw), i + reach + 1)
        smooth.append(sum(raw[a:b]) / (b - a))
    return [(line[i][0], line[i][1], smooth[i]) for i in marks]


def width_at(spec, s):
    """Trailbreite in Metern an der Stelle s."""
    marks = spec["width"]
    for (s0, w0), (s1, w1) in zip(marks, marks[1:]):
        if s < s1:
            return w0 + (w1 - w0) * max(0.0, (s - s0) / (s1 - s0))
    return marks[-1][1]


for _spec in SCENES.values():
    if "parts" in _spec:
        join_parts(_spec)


def auto_knots(points):
    """Griffe wie Blenders Typ „Automatisch“, nahe genug für den Selbsttest."""
    knots = []
    for i, p in enumerate(points):
        a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
        d = tuple((q - r) / 6.0 for q, r in zip(b, a))
        left = tuple(c - v for c, v in zip(p, d))
        right = tuple(c + v for c, v in zip(p, d))
        knots.append((left, p, right, 1.0, 0.0))
    return knots


def selftest():
    # Kurve: gleicher Abstand, Anfang und Ende stimmen.
    knots = auto_knots(start_points())
    points = sample_curve(knots)
    along = distances(points)
    gaps = [b - a for a, b in zip(along, along[1:])]
    assert max(gaps) - min(gaps) < 0.1, (min(gaps), max(gaps))
    assert math.dist(points[-1][:3], knots[-1][1]) < 1e-6
    info = analyse(points)
    assert 550 < info["length"] < 720, info
    assert info["tight"][1] > 10, info
    assert info["steep"][1] < 0.4, info
    # Auch die anderen Startszenen halten Gefälle, Radius und Gelände ein.
    for track_id, spec in SCENES.items():
        line = sample_curve(auto_knots(start_points(track_id)))
        numbers = analyse(line)
        assert numbers["tight"][1] > 9 and numbers["steep"][1] < 0.42, (track_id, numbers)
        (x0, x1), (y0, y1) = spec.get("area", (TERRAIN_X, TERRAIN_Y))
        assert all(x0 + 30 < p[0] < x1 - 30 and y0 + 28 < p[1] < y1 - 28 for p in line), track_id
        assert max(s for _, _, s, _ in spec["jumps"]) < numbers["length"], track_id
    # Das Gefälle wechselt weich: Die Höhe ist stetig und passt zum Anstieg.
    fall = [(0.0, 0.2), (100.0, 0.2), (200.0, 0.4)]
    assert abs(drop_until(200.0, fall) - 50.0) < 1e-9 and abs(drop_until(250.0, fall) - 70.0) < 1e-9
    assert abs(drop_until(-10.0, fall) + 2.0) < 1e-9
    # Projektion findet eine bekannte Stelle samt seitlichem Abstand.
    p, q = points[50], points[51]
    n = math.hypot(q[0] - p[0], q[1] - p[1])
    side = ((q[1] - p[1]) / n, -(q[0] - p[0]) / n)
    s, gap, _, _ = project(points, along, p[0] + side[0] * 3, p[1] + side[1] * 3)
    assert abs(s - along[50]) < 0.3 and abs(gap - 3) < 0.05
    # Profile beginnen und enden am Boden, der Table erreicht seine Höhe.
    for kind, measures in DEFAULTS.items():
        profile = shape_profile(kind, measures)
        assert abs(profile[0][1]) < 1e-9 and abs(profile[-1][1]) < 1e-9, kind
        assert abs(max(h for _, h in profile) - measures["height"]) < 1e-9, kind
    # Dateien: Achsen, Maße und PNG.
    grid = (-10.0, 20.0, 3, 2, [5.0, 6.0, 7.0, 1.0, 2.0, 3.0])
    settings = {"forest": {"seed": 1}, "auto_berm": 1.0}
    text, image = build_files(
        "probe", "Probe", points, [("T", 50.0, "table", DEFAULTS["table"])], [(1, 2, 8)], grid, settings
    )
    d = json.loads(text)
    assert d["points"][0]["pos"] == [0.0, round(points[0][2], 3), 0.0]
    assert d["points"][-1]["pos"][2] == round(-points[-1][1], 3)
    assert d["terrain"]["origin"] == [-10.0, -20.0]
    assert d["terrain"]["min_height"] == 1.0 and d["terrain"]["max_height"] == 7.0
    assert d["features"][0]["shape"]["type"] == "table" and d["trees"][0]["pos"] == [1, -2]
    body = image[image.index(b"IDAT") + 4 :]
    raw = zlib.decompress(body)
    assert len(raw) == 2 * (1 + 6) and raw[1:7] == struct.pack(">HHH", 43690, 54612, 65535)
    print("Selbsttest OK")


# --- Blender ----------------------------------------------------------------------------------

if bpy is not None:
    from bpy.props import (
        EnumProperty,
        FloatProperty,
        IntProperty,
        PointerProperty,
        StringProperty,
    )
    from mathutils import Matrix, Vector
    from mathutils.bvhtree import BVHTree

    MEASURES = ("height", "ramp", "top", "gap", "landing", "length", "count")
    busy = False

    def rebuild(obj):
        """Zeichnet die Schanze neu, wenn sich ein Maß ändert."""
        m = obj.mtb3d
        if m.kind == "NONE":
            return
        measures = {key: getattr(m, key) for key in SHAPES[m.kind][1]}
        profile = shape_profile(m.kind, measures)
        half = BASE_WIDTH * 0.5
        verts, faces = [], []
        for y, z in profile:
            verts += [(-half, y, z), (half, y, z), (-half, y, -0.4), (half, y, -0.4)]
        for i in range(len(profile) - 1):
            a, b = i * 4, i * 4 + 4
            faces += [(a, a + 1, b + 1, b), (a, b, b + 2, a + 2), (a + 1, a + 3, b + 3, b + 1)]
        obj.data.clear_geometry()
        obj.data.from_pydata(verts, [], faces)
        obj.data.update()

    def measure_changed(self, _context):
        if not busy:
            rebuild(self.id_data)

    def measure(name, low, high, text):
        return FloatProperty(
            name=name, min=low, max=high, step=10, precision=2, description=text, update=measure_changed
        )

    class MTB3D_Object(bpy.types.PropertyGroup):
        kind: EnumProperty(
            name="Art",
            items=[("NONE", "Keine", "")]
            + [(key, label, "") for key, (label, _) in SHAPES.items()]
            + [("tree", "Baum", "")],
        )
        height: measure("Höhe", 0.02, 4.0, "Höhe in Metern, bei Wurzeln höchstens 0,12")
        ramp: measure("Rampe", 1.0, 30.0, "Länge der Absprungrampe, länger = flacher")
        top: measure("Plateau", 1.0, 40.0, "Länge zwischen Absprung und Landung")
        gap: measure("Lücke", 1.0, 40.0, "Länge zwischen Absprung und Landung")
        landing: measure("Landung", 2.0, 40.0, "Länge der Landerampe")
        length: measure("Länge", 3.0, 60.0, "Wellen: Abstand von Kuppe zu Kuppe, Wurzeln: ganzes Feld")
        count: IntProperty(name="Anzahl", min=1, max=60, update=measure_changed)
        tree_height: FloatProperty(name="Baumhöhe", default=9.0, min=2.0, max=30.0)

    class MTB3D_Scene(bpy.types.PropertyGroup):
        curve: PointerProperty(
            name="Trailkurve", type=bpy.types.Object, poll=lambda _s, o: o.type == "CURVE"
        )
        terrain: PointerProperty(
            name="Gelände", type=bpy.types.Object, poll=lambda _s, o: o.type == "MESH"
        )
        track_id: StringProperty(
            name="Dateiname", default="abschnitt1", description="Ohne Endung, nur a-z, 0-9 und _"
        )
        display_name: StringProperty(name="Name", default="Abschnitt 1")
        folder: StringProperty(
            name="Ordner", default="//", subtype="DIR_PATH", description="// = neben der .blend-Datei"
        )
        auto_berm: FloatProperty(
            name="Steilkurven", default=1.0, min=0.0, max=1.5, description="0 = keine, 1 = normal"
        )
        trees: FloatProperty(name="Bäume je 100 m", default=45.0, min=0.0, max=200.0)
        clearance: FloatProperty(
            name="Freier Streifen (m)", default=1.5, min=0.0, max=50.0,
            description="Abstand der Bäume vom Trailrand",
        )
        seed: IntProperty(name="Wald-Variante", default=7, min=0)
        sections: StringProperty(description="Trailteile als JSON: Name, Weg, Anteil Bäume und Gras")
        report: StringProperty()

    def settings_of(scene):
        s = scene.mtb3d
        return {
            "forest": {
                "seed": s.seed,
                "per_100m": round(s.trees, 1),
                "clearance": round(s.clearance, 2),
                "depth": 55.0,
            },
            "auto_berm": round(s.auto_berm, 2),
            "sections": json.loads(s.sections or "[]"),
        }

    def trail_points(scene):
        obj = scene.mtb3d.curve
        if obj is None:
            raise ValueError("Keine Trailkurve gewählt.")
        spline = obj.data.splines[0] if obj.data.splines else None
        if spline is None or spline.type != "BEZIER" or len(spline.bezier_points) < 4:
            raise ValueError("Der Trail muss eine Bézier-Kurve mit mindestens 4 Punkten sein.")
        if spline.use_cyclic_u:
            raise ValueError("Die Trailkurve darf nicht geschlossen sein (Alt+C öffnet sie).")
        # Im Bearbeitungsmodus stehen die neuesten Werte erst nach diesem Aufruf in den Daten.
        if obj.mode == "EDIT":
            obj.update_from_editmode()
        w = obj.matrix_world
        return sample_curve(
            [
                (tuple(w @ p.handle_left), tuple(w @ p.co), tuple(w @ p.handle_right), p.radius, p.tilt)
                for p in spline.bezier_points
            ]
        )

    def jumps_of(scene):
        return [o for o in scene.objects if o.type == "MESH" and o.mtb3d.kind in SHAPES]

    def align(scene, points=None):
        """Setzt alle Schanzen genau auf den Trail und dreht sie in Fahrtrichtung."""
        points = points or trail_points(scene)
        along = distances(points)
        placed = []
        for obj in jumps_of(scene):
            x, y, _ = obj.matrix_world.translation
            s, gap, here, direction = project(points, along, x, y)
            forward = Vector(direction)
            right = forward.cross(Vector((0, 0, 1))).normalized()
            up = right.cross(forward)
            turn = Matrix((right, forward, up)).transposed()
            obj.matrix_world = Matrix.Translation(here) @ turn.to_4x4()
            placed.append((obj, s, gap))
        return points, placed

    def terrain_grid(scene, context):
        obj = scene.mtb3d.terrain
        if obj is None:
            raise ValueError("Kein Gelände gewählt.")
        graph = context.evaluated_depsgraph_get()
        tree = BVHTree.FromObject(obj, graph)
        if not all(abs(v) < 1e-4 for v in obj.matrix_world.to_euler()):
            raise ValueError("Das Gelände darf nicht gedreht sein.")
        w = obj.matrix_world
        back = w.inverted()
        corners = [w @ Vector(c) for c in obj.evaluated_get(graph).bound_box]
        x0, x1 = min(c.x for c in corners), max(c.x for c in corners)
        y0, y1 = min(c.y for c in corners), max(c.y for c in corners)
        top = max(c.z for c in corners) + 10.0
        cols, rows = int((x1 - x0) / CELL + 1.001), int((y1 - y0) / CELL + 1.001)
        if cols * rows > 2_000_000:
            raise ValueError("Das Gelände ist zu groß (höchstens rund 2,8 × 2,8 km).")
        down = Vector((0, 0, -1))
        heights, missing = [], 0
        last = 0.0
        for r in range(rows):
            y = min(max(y1 - r * CELL, y0 + 0.001), y1 - 0.001)
            for c in range(cols):
                x = min(max(x0 + c * CELL, x0 + 0.001), x1 - 0.001)
                hit = tree.ray_cast(back @ Vector((x, y, top)), down)[0]
                if hit is None:
                    missing += 1
                else:
                    last = (w @ hit).z
                heights.append(last)
        if missing > cols * rows * 0.01:
            raise ValueError("Das Gelände hat Löcher oder ist nicht rechteckig.")
        return x0, y1, cols, rows, heights

    def number(value, digits=0):
        return f"{value:.{digits}f}".replace(".", ",")

    def check(scene):
        """Richtet Schanzen aus und liefert (Kennzahlen als Text, Liste der Probleme)."""
        points, placed = align(scene)
        info = analyse(points)
        lines = [
            f"Länge {number(info['length'])} m, Höhe {number(info['drop'])} m",
            f"Gefälle im Mittel {number(100 * info['drop'] / info['length'], 1)} %",
            f"Steilste Stelle {number(100 * info['steep'][1])} % bei {number(info['steep'][0])} m",
            f"Engste Kurve {number(info['tight'][1])} m Radius bei {number(info['tight'][0])} m",
        ]
        problems = []
        if info["steep"][1] > 0.45:
            problems.append(f"Zu steil bei {number(info['steep'][0])} m (höchstens 45 %)")
        if info["tight"][1] < 8.0:
            problems.append(f"Kurve zu eng bei {number(info['tight'][0])} m (mindestens 8 m Radius)")
        for obj, s, gap in placed:
            if gap > 15:
                problems.append(f"{obj.name} lag {number(gap)} m neben dem Trail")
            m = obj.mtb3d
            size = {key: getattr(m, key) for key in SHAPES[m.kind][1]}
            end = s + max(y for y, _ in shape_profile(m.kind, size))
            if s < 15 or end > info["length"] - 30:
                problems.append(f"{obj.name} liegt zu nah an Start oder Ziel")
            lines.append(f"{obj.name}: bei {number(s)} m")
        return points, placed, lines, problems

    def export(scene, context, folder):
        track_id = scene.mtb3d.track_id.strip()
        if not track_id or not all(c in "abcdefghijklmnopqrstuvwxyz0123456789_" for c in track_id):
            raise ValueError("Dateiname: nur a-z, 0-9 und _ verwenden.")
        points, placed, lines, problems = check(scene)
        features = []
        for obj, s, _ in placed:
            m = obj.mtb3d
            measures = {
                key: getattr(m, key) if key == "count" else round(getattr(m, key), 2)
                for key in SHAPES[m.kind][1]
            }
            features.append((obj.name, s, m.kind, measures))
        trees = [
            (*o.matrix_world.translation[:2], o.mtb3d.tree_height)
            for o in scene.objects
            if o.mtb3d.kind == "tree"
        ]
        text, image = build_files(
            track_id,
            scene.mtb3d.display_name,
            points,
            features,
            trees,
            terrain_grid(scene, context),
            settings_of(scene),
        )
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, track_id + ".json"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        with open(os.path.join(folder, track_id + ".png"), "wb") as f:
            f.write(image)
        return lines, problems

    def material(name, color):
        m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
        m.diffuse_color = color
        return m

    def add_jump(scene, name, kind, location, measures=None):
        global busy
        obj = bpy.data.objects.new(name, bpy.data.meshes.new(name))
        obj.data.materials.append(material("Schanze", (0.8, 0.3, 0.12, 1)))
        scene.collection.objects.link(obj)
        busy = True
        obj.mtb3d.kind = kind
        for key, value in {**DEFAULTS[kind], **(measures or {})}.items():
            setattr(obj.mtb3d, key, value)
        busy = False
        rebuild(obj)
        obj.show_in_front = True
        obj.matrix_world = Matrix.Translation(location)
        return obj

    def add_tree(scene, location, height=9.0):
        global busy
        mesh = bpy.data.meshes.get("Baum")
        if mesh is None:
            mesh = bpy.data.meshes.new("Baum")
            ring = [(math.cos(a * math.tau / 8), math.sin(a * math.tau / 8)) for a in range(8)]
            verts = [(x * 0.2, y * 0.2, 0) for x, y in ring] + [(x * 0.2, y * 0.2, 2) for x, y in ring]
            verts += [(x * 2, y * 2, 2) for x, y in ring] + [(0, 0, 9)]
            faces = [(i, (i + 1) % 8, 8 + (i + 1) % 8, 8 + i) for i in range(8)]
            faces += [(16 + i, 16 + (i + 1) % 8, 24) for i in range(8)]
            mesh.from_pydata(verts, [], faces)
            mesh.materials.append(material("Baum", (0.1, 0.35, 0.1, 1)))
        obj = bpy.data.objects.new("Baum", mesh)
        scene.collection.objects.link(obj)
        busy = True
        obj.mtb3d.kind = "tree"
        obj.mtb3d.tree_height = height
        busy = False
        obj.location = location
        return obj

    def create_start_scene(scene, track_id="abschnitt1"):
        """Gelände, Trailkurve, Schanzen, Slalombäume und Waldwerte einer Startszene."""
        spec = SCENES[track_id]
        s = scene.mtb3d
        s.track_id, s.display_name = track_id, spec["name"]
        s.trees, s.clearance, s.seed = spec["forest"]
        # Trailteile haben kein eigenes Bedienfeld, sie reisen als Text in der Datei mit.
        s.sections = json.dumps(spec.get("sections", []), ensure_ascii=False)
        (x0, x1), (y0, y1) = spec.get("area", (TERRAIN_X, TERRAIN_Y))
        nx = int((x1 - x0) / TERRAIN_STEP) + 1
        ny = int((y1 - y0) / TERRAIN_STEP) + 1
        verts = []
        for r in range(ny):
            y = y0 + r * TERRAIN_STEP
            for c in range(nx):
                x = x0 + c * TERRAIN_STEP
                verts.append((x, y, terrain_height(x, y, spec["terrain"])))
        faces = [
            (r * nx + c, r * nx + c + 1, (r + 1) * nx + c + 1, (r + 1) * nx + c)
            for r in range(ny - 1)
            for c in range(nx - 1)
        ]
        mesh = bpy.data.meshes.new("Gelände")
        mesh.from_pydata(verts, [], faces)
        mesh.shade_smooth()
        mesh.materials.append(material("Wiese", (0.25, 0.32, 0.16, 1)))
        terrain = bpy.data.objects.new("Gelände", mesh)
        scene.collection.objects.link(terrain)

        line = bpy.data.curves.new("Trailbreite", "CURVE")
        line.dimensions = "2D"
        spline = line.splines.new("POLY")
        spline.points.add(1)
        spline.points[0].co = (-BASE_WIDTH / 2, 0, 0, 1)
        spline.points[1].co = (BASE_WIDTH / 2, 0, 0, 1)
        section = bpy.data.objects.new("Trailbreite", line)
        scene.collection.objects.link(section)
        section.hide_set(True)
        section.hide_render = True

        data = bpy.data.curves.new("Trail", "CURVE")
        data.dimensions = "3D"
        data.twist_mode = "Z_UP"
        data.resolution_u = 12
        data.bevel_mode = "OBJECT"
        data.bevel_object = section
        points = start_points(track_id)
        spline = data.splines.new("BEZIER")
        spline.bezier_points.add(len(points) - 1)
        for p, co, s in zip(spline.bezier_points, points, distances(points)):
            p.co = co
            p.radius = width_at(spec, s) / BASE_WIDTH
            p.handle_left_type = p.handle_right_type = "AUTO"
        data.materials.append(material("Trail", (0.75, 0.5, 0.25, 1)))
        trail = bpy.data.objects.new("Trail", data)
        trail.show_in_front = True
        scene.collection.objects.link(trail)
        scene.mtb3d.curve, scene.mtb3d.terrain = trail, terrain
        bpy.context.view_layer.update()

        samples = trail_points(scene)
        along = distances(samples)

        def at(s, side=0.0):
            i = min(range(len(along)), key=lambda k: abs(along[k] - s))
            i = min(max(i, 1), len(samples) - 2)
            p, a, b = samples[i], samples[i - 1], samples[i + 1]
            n = math.hypot(b[0] - a[0], b[1] - a[1])
            return (p[0] + (b[1] - a[1]) / n * side, p[1] - (b[0] - a[0]) / n * side, p[2])

        for name, kind, s, measures in spec["jumps"]:
            add_jump(scene, name, kind, at(s), measures)
        for s, side in spec["trees"]:
            add_tree(scene, at(s, side))
        align(scene, samples)
        # Ohne Oberfläche stünden die neuen Objekte sonst noch im Nullpunkt.
        bpy.context.view_layer.update()
        return trail

    # --- Bedienung ---

    class Base:
        bl_options = {"REGISTER", "UNDO"}

        def execute(self, context):
            try:
                return self.run(context) or {"FINISHED"}
            except (ValueError, OSError) as error:
                context.scene.mtb3d.report = f"FEHLER: {error}"
                self.report({"ERROR"}, str(error))
                return {"CANCELLED"}

    class MTB3D_OT_start(Base, bpy.types.Operator):
        bl_idname = "mtb3d.start_scene"
        bl_label = "Startszene anlegen"
        bl_description = "Gelände, Trailkurve und Schanzen eines fertigen Trails anlegen"
        track: EnumProperty(items=[(key, spec["name"], "") for key, spec in SCENES.items()])

        def run(self, context):
            trail = create_start_scene(context.scene, self.track)
            for area in context.screen.areas if context.screen else []:
                if area.type == "VIEW_3D":
                    area.spaces.active.clip_end = 5000
            for o in context.selected_objects:
                o.select_set(False)
            trail.select_set(True)
            context.view_layer.objects.active = trail

    class MTB3D_OT_jump(Base, bpy.types.Operator):
        bl_idname = "mtb3d.add_jump"
        bl_label = "Schanze"
        bl_description = "Neue Schanze auf dem Trail, an der Stelle nächst dem 3D-Cursor"
        kind: EnumProperty(items=[(key, label, "") for key, (label, _) in SHAPES.items()])

        def run(self, context):
            scene = context.scene
            obj = add_jump(scene, SHAPES[self.kind][0], self.kind, scene.cursor.location)
            context.view_layer.update()
            align(scene)
            for o in context.selected_objects:
                o.select_set(False)
            obj.select_set(True)
            context.view_layer.objects.active = obj

    class MTB3D_OT_tree(Base, bpy.types.Operator):
        bl_idname = "mtb3d.add_tree"
        bl_label = "Baum"
        bl_description = "Einzelner Baum am 3D-Cursor, auch mitten auf dem Trail"

        def run(self, context):
            add_tree(context.scene, context.scene.cursor.location)

    class MTB3D_OT_ground(Base, bpy.types.Operator):
        bl_idname = "mtb3d.drop_to_ground"
        bl_label = "Punkte auf das Gelände legen"
        bl_description = "Legt die ausgewählten Kurvenpunkte auf die Geländehöhe"

        def run(self, context):
            scene = context.scene
            obj, ground = scene.mtb3d.curve, scene.mtb3d.terrain
            if obj is None or ground is None:
                raise ValueError("Trailkurve und Gelände müssen gewählt sein.")
            tree = BVHTree.FromObject(ground, context.evaluated_depsgraph_get())
            back, w = ground.matrix_world.inverted(), obj.matrix_world
            moved = 0
            for p in obj.data.splines[0].bezier_points:
                if not p.select_control_point:
                    continue
                here = w @ p.co
                hit = tree.ray_cast(back @ Vector((here.x, here.y, 5000)), Vector((0, 0, -1)))[0]
                if hit is not None:
                    lift = (ground.matrix_world @ hit).z - here.z
                    for name in ("co", "handle_left", "handle_right"):
                        value = getattr(p, name).copy()
                        value.z += lift
                        setattr(p, name, value)
                    moved += 1
            if not moved:
                raise ValueError("Zuerst im Bearbeitungsmodus Kurvenpunkte auswählen.")
            obj.data.update_tag()

    class MTB3D_OT_check(Base, bpy.types.Operator):
        bl_idname = "mtb3d.check"
        bl_label = "Ausrichten und prüfen"
        bl_description = "Setzt Schanzen genau auf den Trail und zeigt Gefälle, Radien und Probleme"

        def run(self, context):
            _, _, lines, problems = check(context.scene)
            context.scene.mtb3d.report = "\n".join([f"ACHTUNG: {p}" for p in problems] + lines)

    class MTB3D_OT_export(Base, bpy.types.Operator):
        bl_idname = "mtb3d.export"
        bl_label = "Exportieren"
        bl_description = "Schreibt JSON und PNG. Beide Dateien ins Spielfenster ziehen"

        def run(self, context):
            scene = context.scene
            if scene.mtb3d.folder.startswith("//") and not bpy.data.filepath:
                raise ValueError("Zuerst die .blend-Datei speichern oder einen Ordner wählen.")
            folder = bpy.path.abspath(scene.mtb3d.folder)
            lines, problems = export(scene, context, folder)
            done = f"Exportiert nach {folder}"
            scene.mtb3d.report = "\n".join([done] + [f"ACHTUNG: {p}" for p in problems] + lines)
            self.report({"INFO"}, done)

    class MTB3D_PT_panel(bpy.types.Panel):
        bl_label = "Peer's Bike Simulator"
        bl_space_type = "VIEW_3D"
        bl_region_type = "UI"
        bl_category = "MTB3D"

        def draw(self, context):
            s, layout = context.scene.mtb3d, self.layout
            if s.curve is None:
                layout.label(text="Startszene anlegen:")
                for key, spec in SCENES.items():
                    layout.operator("mtb3d.start_scene", text=spec["name"], icon="ADD").track = key
                layout.label(text="oder eigene Objekte wählen:")
            layout.prop(s, "curve")
            layout.prop(s, "terrain")
            layout.operator("mtb3d.drop_to_ground", icon="SNAP_ON")

            box = layout.box()
            box.label(text="Neu am 3D-Cursor")
            row = box.grid_flow(columns=2, align=True)
            for key, (label, _) in SHAPES.items():
                row.operator("mtb3d.add_jump", text=label).kind = key
            row.operator("mtb3d.add_tree")

            obj = context.object
            if obj is not None and obj.mtb3d.kind in SHAPES:
                box = layout.box()
                box.label(text=f"{obj.name} ({SHAPES[obj.mtb3d.kind][0]})")
                for key in SHAPES[obj.mtb3d.kind][1]:
                    box.prop(obj.mtb3d, key)

            if obj is not None and obj.mtb3d.kind == "tree":
                layout.prop(obj.mtb3d, "tree_height")

            box = layout.box()
            for key in ("auto_berm", "trees", "clearance", "seed"):
                box.prop(s, key)

            box = layout.box()
            for key in ("track_id", "display_name", "folder"):
                box.prop(s, key)
            box.operator("mtb3d.check", icon="CHECKMARK")
            box.operator("mtb3d.export", icon="EXPORT")
            for line in s.report.split("\n") if s.report else []:
                box.label(text=line)

    CLASSES = (
        MTB3D_Object,
        MTB3D_Scene,
        MTB3D_OT_start,
        MTB3D_OT_jump,
        MTB3D_OT_tree,
        MTB3D_OT_ground,
        MTB3D_OT_check,
        MTB3D_OT_export,
        MTB3D_PT_panel,
    )

    def register():
        for c in CLASSES:
            bpy.utils.register_class(c)
        bpy.types.Object.mtb3d = PointerProperty(type=MTB3D_Object)
        bpy.types.Scene.mtb3d = PointerProperty(type=MTB3D_Scene)

    def unregister():
        del bpy.types.Scene.mtb3d
        del bpy.types.Object.mtb3d
        for c in reversed(CLASSES):
            bpy.utils.unregister_class(c)


def main():
    if "--selbsttest" in sys.argv:
        selftest()
        return
    if bpy is None:
        print(__doc__)
        return
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if args[:1] == ["szene"]:
        bpy.ops.wm.read_factory_settings(use_empty=True)
    register()
    if args:
        if args[:1] == ["export"] and len(args) == 2:
            lines, problems = export(bpy.context.scene, bpy.context, args[1])
            print("\n".join([f"ACHTUNG: {p}" for p in problems] + lines))
        elif args[:1] == ["szene"] and len(args) == 3 and args[1] in SCENES:
            create_start_scene(bpy.context.scene, args[1])
            lines, problems = export(bpy.context.scene, bpy.context, args[2])
            print("\n".join([f"ACHTUNG: {p}" for p in problems] + lines))
        # Das Python-Modul bpy 4.2 stürzt beim Aufräumen ab, sobald eine Klasse Rückrufe hat.
        # Hier ist alles geschrieben, deshalb ohne Aufräumen beenden.
        sys.stdout.flush()
        os._exit(0)


if __name__ == "__main__":
    main()
