"""Exportiert eine geschlossene Blender-Kurve als Strecken-JSON für den Schotter-Cup.

Zweck: Grobform einer Strecke in Blender zeichnen, Feinschliff im Spiel-Editor (F3).

Umrechnung (Blender: X Ost, Y Nord, Z oben → Spiel: X Ost, −Z Nord, Y oben):
- Kontrollpunkt (x, y, z) in Weltkoordinaten  →  "pos": [x, -y], "height": z
- Radius des Punkts (Alt+S)                    →  "width": Radius × Grundbreite
- Neigung des Punkts (Ctrl+T, Tilt)            →  "bank_deg" (+ = rechter Rand tiefer)
Bei Bézier-Kurven zählen nur die Kontrollpunkte, nicht die Anfasser. Punkt 0 ist
die Start-/Ziellinie, die Punktreihenfolge ist die Fahrtrichtung.

Gibt es die Zieldatei schon, bleiben id, Name, Runden, Objekte und Gelände erhalten.
Stimmt die Punktzahl überein, auch Untergrund und Ränder je Punkt.

Aufruf in Blender (Kurve auswählen, dann im Texteditor ausführen) oder headless:
    blender --background strecke.blend --python tools/blender/export_track.py -- \
        content/tracks/meine_strecke.json [Objektname] [Grundbreite]
Danach prüfen: cargo run -p track --release --example vorschau -- <datei> <bild.svg>

Ohne Blender testbar: python3 tools/blender/export_track.py --selbsttest
"""

import json
import math
import os
import sys

DEFAULT_WIDTH = 12.0


def build_track(points, path, base_width=DEFAULT_WIDTH, track_id=None):
    """points: Liste von (x, y, z, radius, tilt_rad) in Blender-Weltkoordinaten."""
    if len(points) < 4:
        raise ValueError("Die Kurve braucht mindestens 4 Kontrollpunkte.")
    old = None
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            old = json.load(f)
    if track_id is None:
        track_id = os.path.splitext(os.path.basename(path))[0]
    track = old if old is not None else {
        "id": track_id,
        "display_name": track_id.replace("_", " ").title(),
        "laps": 3,
        "objects": [],
        # Startwerte für das Gelände, im Spiel-Editor unter „Gelände“ anpassbar.
        "terrain": {
            "surface": "grass",
            "cell_size": 2.0,
            "margin": 40.0,
            "shoulder": 8.0,
            "smoothing": 30.0,
            "rim_height": 0.0,
            "rim_start": 16.0,
            "rim_width": 30.0,
        },
    }
    old_points = (old or {}).get("points", [])
    keep = len(old_points) == len(points)
    out = []
    for i, (x, y, z, radius, tilt) in enumerate(points):
        p = {
            "pos": [round(x, 2), round(-y, 2)],
            "height": round(z, 2),
            "width": round(max(radius, 0.01) * base_width, 2),
            "bank_deg": round(math.degrees(tilt), 1),
        }
        if keep:
            for key in ("surface", "left", "right"):
                if key in old_points[i]:
                    p[key] = old_points[i][key]
        out.append(p)
    track["points"] = out
    return track


def write_track(track, path):
    with open(path, "w", encoding="utf-8") as f:
        json.dump(track, f, ensure_ascii=False, indent=2)
        f.write("\n")


def curve_points(obj):
    """Kontrollpunkte des ersten Splines einer Kurve in Weltkoordinaten."""
    if obj is None or obj.type != "CURVE":
        raise ValueError("Bitte ein Kurvenobjekt auswählen.")
    spline = obj.data.splines[0]
    if not spline.use_cyclic_u:
        raise ValueError("Die Kurve muss geschlossen sein (Alt+C).")
    mw = obj.matrix_world
    pts = spline.bezier_points if spline.type == "BEZIER" else spline.points
    result = []
    for p in pts:
        co = mw @ p.co.to_3d()
        result.append((co.x, co.y, co.z, p.radius, p.tilt))
    return result


def selftest():
    import tempfile

    # Quadrat 60 × 60 m mit Höhe und Neigung an einem Punkt.
    pts = [(0, 0, 0, 1, 0), (60, 0, 1, 1, math.radians(8)), (60, 60, 0, 1.2, 0), (0, 60, 0, 1, 0)]
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "test_quadrat.json")
        t = build_track(pts, path)
        assert t["id"] == "test_quadrat" and len(t["points"]) == 4
        assert t["points"][1] == {"pos": [60, 0], "height": 1, "width": 12.0, "bank_deg": 8.0}
        assert t["points"][2]["pos"] == [60, -60] and t["points"][2]["width"] == 14.4
        t["points"][0]["surface"] = "asphalt"
        t["display_name"] = "Behalten"
        write_track(t, path)
        t2 = build_track(pts, path)
        assert t2["display_name"] == "Behalten" and t2["points"][0]["surface"] == "asphalt"
    print("Selbsttest OK")


def main():
    if "--selbsttest" in sys.argv:
        selftest()
        return
    import bpy

    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    path = args[0] if args else bpy.path.abspath("//strecke.json")
    obj = bpy.data.objects[args[1]] if len(args) > 1 else bpy.context.active_object
    base_width = float(args[2]) if len(args) > 2 else DEFAULT_WIDTH
    track = build_track(curve_points(obj), path, base_width)
    write_track(track, path)
    print(f"Strecke mit {len(track['points'])} Punkten geschrieben: {path}")


if __name__ == "__main__":
    main()
