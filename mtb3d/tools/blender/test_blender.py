"""Prüft das Add-on in echtem Blender: Startszene, Export, Änderungen, erneuter Export.

Aufruf mit dem Blender-Modul:  uv run --python 3.11 --with 'bpy==4.2.*' tools/blender/test_blender.py [Ordner]
oder mit installiertem Blender: blender -b --factory-startup -P tools/blender/test_blender.py -- [Ordner]
Mit Ordner bleiben die Dateien der Startszene dort liegen, z. B. content/tracks.
"""

import json
import math
import os
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy  # noqa: E402

import mtb3d_trail as addon  # noqa: E402


def load(folder):
    with open(os.path.join(folder, "abschnitt1.json"), encoding="utf-8") as f:
        return json.load(f)


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    addon.register()
    scene = bpy.context.scene
    start = time.time()
    assert bpy.ops.mtb3d.start_scene(track="abschnitt1") == {"FINISHED"}
    print(f"Startszene: {time.time() - start:.1f} s")

    with tempfile.TemporaryDirectory() as tmp:
        folder = args[0] if args else tmp
        scene.mtb3d.folder = os.path.abspath(folder) + os.sep
        start = time.time()
        assert bpy.ops.mtb3d.export() == {"FINISHED"}, scene.mtb3d.report
        print(f"Export: {time.time() - start:.1f} s\n{scene.mtb3d.report}")
        assert "ACHTUNG" not in scene.mtb3d.report
        before = load(folder)
        assert len(before["features"]) == 4 and len(before["trees"]) == 3

        # Das Band in der Ansicht liegt flach und ist so breit wie der Trail.
        trail = scene.mtb3d.curve
        mesh = trail.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        up = [abs(p.normal.z) for p in mesh.polygons]
        assert min(up) > 0.9, f"Trailband steht hochkant: {min(up)}"

        # Neigung: positiv heißt rechter Rand tiefer (Beginn: Fahrt nach Nordost).
        points = trail.data.splines[0].bezier_points
        points[0].tilt = math.radians(20)
        bpy.context.view_layer.update()
        mesh = trail.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        a, b = (mesh.vertices[i].co for i in (0, 1))
        forward = points[1].co - points[0].co
        side = (b - a).x * forward.y - (b - a).y * forward.x
        right, left = (b, a) if side > 0 else (a, b)
        assert right.z < left.z, "Neigung hat das falsche Vorzeichen"
        points[0].tilt = 0.0

        # Kurve verschieben und Schanze ändern, wie es Marco tun würde.
        scene.mtb3d.folder = tmp + os.sep
        for i in (4, 5, 6):
            points[i].co.x += 8.0
        table = bpy.data.objects["Table"]
        table.mtb3d.top = 10.0
        table.location.x += 3.0
        bpy.context.view_layer.update()
        assert bpy.ops.mtb3d.export() == {"FINISHED"}, scene.mtb3d.report
        after = load(tmp)
        shape = next(f for f in after["features"] if f["name"] == "Table")["shape"]
        assert shape["top"] == 10.0
        moved = max(math.dist(p["pos"], q["pos"]) for p, q in zip(before["points"], after["points"]))
        assert moved > 5.0, moved

        # Neue Schanze am 3D-Cursor landet auf dem Trail.
        scene.cursor.location = points[-3].co
        assert bpy.ops.mtb3d.add_jump(kind="waves") == {"FINISHED"}
        assert bpy.ops.mtb3d.check() == {"FINISHED"}
        assert "Wellen.001" in scene.mtb3d.report
        assert bpy.ops.mtb3d.add_jump(kind="roots") == {"FINISHED"}
        assert bpy.ops.mtb3d.check() == {"FINISHED"}
        assert "Wurzeln" in scene.mtb3d.report

        # Punkte auf das Gelände legen.
        points[7].co.z += 30.0
        points[7].select_control_point = True
        assert bpy.ops.mtb3d.drop_to_ground() == {"FINISHED"}
        ground = addon.terrain_height(points[7].co.x, points[7].co.y)
        assert abs(points[7].co.z - ground) < 0.5, (points[7].co.z, ground)
    print("Blender-Test OK")
    # Das Python-Modul bpy 4.2 stürzt beim Aufräumen ab (siehe Add-on, main).
    sys.stdout.flush()
    os._exit(0)


main()
