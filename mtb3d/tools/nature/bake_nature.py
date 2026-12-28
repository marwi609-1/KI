"""Baut Bäume, Felsen, Gras und Farn für das Spiel aus Modellen von Poly Haven (CC0).

Aus einer Tanne mit einzelnen Nadeln entstehen Bilder von Astfächern. Leichte Bäume tragen diese
Bilder auf Karten in Etagen um den Stamm. Für die Ferne wird derselbe Baum mit echten Nadeln
abgebildet, das Bild steht auf drei gekreuzten Flächen. Felsen werden nur vereinfacht.
Grasbüschel werden von der Seite abgebildet und stehen auf drei Flächen im Dreieck, Farn
besteht aus gebogenen Wedeln.

Ergebnis: `content/models/nature.glb` (Netze ohne Material) und dazu eine Textur für alles,
`content/textures/nature_color.jpg` und `nature_alpha.jpg`, für Gras und Farn `grass_*.jpg`. Namen der Netze: siehe
`crates/game/src/nature.rs`.

Aufruf aus mtb3d/ (etwa eine Minute, 2 GB Speicher). <quellen> enthält je Modell einen Ordner mit
der glTF-Fassung in 1k: fir_sapling_medium, rock_moss_set_02, grass_medium_01, grass_medium_02 und
fern_02. Zu Gras und Farn gehört die einzeln angebotene Alpha-Maske (textures/<name>_alpha_1k.png).
uv run --python 3.11 --with bpy==4.2.0 --with scipy --with pillow \
    tools/nature/bake_nature.py <quellen>
"""

import math
import os
import sys
import tempfile
from pathlib import Path

import bpy
import numpy as np
from PIL import Image
from scipy import ndimage
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(sys.argv[-1]).resolve()
FIR = SOURCE / "fir_sapling_medium"
ROCKS = SOURCE / "rock_moss_set_02"
WORK = Path(tempfile.mkdtemp())

# Aufteilung der Textur in Bildpunkten: links, oben, rechts, unten. Rechts liegen die Felsen.
SIZE = (2048, 1024)
FANS = [(0, 0, 512, 384), (512, 0, 1024, 384), (0, 384, 512, 768), (512, 384, 1024, 768)]
BARK = (0, 768, 512, 1024)
WHOLE = [(520, 768, 680, 1024), (688, 768, 848, 1024), (856, 768, 1016, 1024)]
ROCK_AREA = (1024, 0, 2048, 1024)
# Je Fächer drei Äste des Vorbilds: Mitte, links, rechts.
FAN_BRANCHES = [(33, 0, 35), (7, 20, 24), (0, 36, 33), (24, 7, 35)]
FAN_LENGTH, FAN_WIDTH = 2.6, 1.95
# Am Baum sind die Fächer breiter als im Bild, das macht die Krone dichter.
FAN_STRETCH = 1.25
TREE_HEIGHT = 9.5
WHOLE_HEIGHT = 9.8
# Je Baumart: Etagen, Radius der Krone unten in Metern, Beginn der Krone als Anteil der Höhe.
TREES = [(17, 2.1, 0.12), (15, 1.75, 0.18), (17, 1.95, 0.26)]
ROCK_FACES = 260

# Eigene Textur für Gras und Farn.
GRASS_SIZE = (1024, 512)
TUFT_AREAS = [(0, 0, 512, 256), (512, 0, 1024, 256), (0, 256, 512, 512)]
FROND_AREAS = [(512, 256, 1024, 384), (512, 384, 1024, 512)]
# Breite der Grasbilder und Höhe je Bild in Metern. Leere Fläche über dem Gras kostet Bildrate.
TUFT_WIDTH = 1.1
TUFT_HEIGHTS = [0.33, 0.5, 0.43]
# Je Bild: Vorbild, Lage nach rechts, Tiefe, Größe.
TUFTS = [
    [("01_large_a", -0.27, 0.0, 1.7), ("01_large_b", 0.24, 0.1, 1.8), ("01_large_c", 0.0, -0.1, 1.7),
     ("01_mid_a", 0.02, 0.1, 2.0), ("01_mid_b", -0.38, -0.1, 1.7), ("01_mid_c", 0.39, -0.1, 1.7),
     ("02_c", 0.1, 0.15, 1.5)],
    [("02_e", 0.0, 0.0, 1.25), ("02_d", -0.24, 0.1, 1.25), ("02_b", 0.27, 0.1, 1.4),
     ("02_c", 0.2, -0.1, 1.3), ("02_a", -0.38, -0.1, 1.3)],
    [("01_large_b", 0.1, 0.0, 1.6), ("01_mid_a", -0.2, 0.05, 2.1), ("02_d", 0.0, 0.1, 1.5),
     ("01_mid_c", -0.38, 0.0, 1.8), ("01_tall_a", -0.1, 0.1, 1.5), ("01_tall_b", 0.25, 0.1, 1.5),
     ("01_small_a", 0.36, 0.0, 1.8)],
]


class Fir:
    """Netz eines Baums, zerlegt in Stamm, Äste und Nadelzweige."""

    def __init__(self, name):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=str(FIR / "fir_sapling_medium.gltf"))
        obj = bpy.data.objects[f"fir_sapling_medium_{name}_LOD0"]
        mesh = obj.data
        v = np.empty(len(mesh.vertices) * 3, np.float32)
        mesh.vertices.foreach_get("co", v)
        self.v = v.reshape(-1, 3) @ np.array(obj.matrix_world)[:3, :3].T
        faces = len(mesh.polygons)
        t = np.empty(faces * 3, np.int32)
        mesh.loops.foreach_get("vertex_index", t)
        self.t = t.reshape(-1, 3)
        self.material = np.empty(faces, np.int32)
        mesh.polygons.foreach_get("material_index", self.material)
        uv = np.empty(faces * 6, np.float32)
        mesh.uv_layers[0].data.foreach_get("uv", uv)
        self.uv = uv.reshape(-1, 3, 2)

        # Zusammenhängende Teile. Punkte am selben Ort gelten als verbunden.
        _, same = np.unique(np.round(self.v * 2000).astype(np.int64), axis=0, return_inverse=True)
        e = same.ravel()[self.t]
        links = (np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 2]])
        graph = coo_matrix((np.ones(len(e) * 2), links), shape=(e.max() + 1,) * 2)
        part = connected_components(graph, directed=False)[1][e[:, 0]]

        wood = part[self.material == 0]
        ids, count = np.unique(wood, return_counts=True)
        self.branches = [np.flatnonzero(part == i) for i in ids[count < 1000]]
        points = [self.v[np.unique(self.t[b])] for b in self.branches]
        owner = np.repeat(np.arange(len(points)), [len(p) for p in points])
        # Jeder Nadelzweig gehört zum nächsten Ast.
        twigs = np.flatnonzero(self.material == 1)
        _, group = np.unique(part[twigs], return_inverse=True)
        center = np.zeros((group.max() + 1, 3))
        np.add.at(center, group, self.v[self.t[twigs]].mean(1))
        center /= np.bincount(group)[:, None]
        gap, near = cKDTree(np.concatenate(points)).query(center)
        of = np.where(gap < 0.4, owner[near], -1)[group]
        self.twigs = [twigs[of == k] for k in range(len(points))]
        out = [np.hypot(p[:, 0], p[:, 1]) for p in points]
        self.base = np.array([p[r.argmin()] for p, r in zip(points, out)])
        self.tip = np.array([p[r.argmax()] for p, r in zip(points, out)])
        self.height = self.v[:, 2].max()

    def branch(self, k):
        """Ein Ast mit Nadeln, gedreht: Er liegt entlang X, oben ist Z."""
        faces = np.r_[self.branches[k], self.twigs[k]]
        x = self.tip[k] - self.base[k]
        x /= np.linalg.norm(x)
        y = np.cross([0, 0, 1], x)
        y /= np.linalg.norm(y)
        frame = np.array([x, y, np.cross(x, y)]).T
        return (self.v[self.t[faces]] - self.base[k]) @ frame, self.uv[faces], self.material[faces]


def shoot(size, center, span, side_view):
    """Bild der Szene ohne Perspektive im gleichmäßigen Himmelslicht, Hintergrund durchsichtig."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 32
    scene.cycles.max_bounces = 2
    scene.cycles.transparent_max_bounces = 48
    scene.cycles.use_denoising = False
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 8
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"
    scene.world = bpy.data.worlds.new("Himmel")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
    lens = bpy.data.cameras.new("Kamera")
    lens.type = "ORTHO"
    lens.ortho_scale = span
    camera = bpy.data.objects.new("Kamera", lens)
    camera.location = center
    camera.rotation_euler = (math.pi / 2, 0, 0) if side_view else (0, 0, 0)
    bpy.context.collection.objects.link(camera)
    scene.camera = camera
    scene.render.filepath = str(WORK / "bild.png")
    bpy.ops.render.render(write_still=True)
    return Image.open(WORK / "bild.png").convert("RGBA").copy()


def render(corners, uv, material, size, center, span, side_view):
    """Bild aus einzelnen Dreiecken des Baums."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    n = len(corners)
    mesh = bpy.data.meshes.new("Baum")
    mesh.from_pydata([], [], [])
    mesh.vertices.add(n * 3)
    mesh.vertices.foreach_set("co", corners.astype(np.float32).ravel())
    mesh.loops.add(n * 3)
    mesh.loops.foreach_set("vertex_index", np.arange(n * 3, dtype=np.int32))
    mesh.polygons.add(n)
    mesh.polygons.foreach_set("loop_start", np.arange(0, n * 3, 3, dtype=np.int32))
    mesh.polygons.foreach_set("material_index", material.astype(np.int32))
    mesh.update(calc_edges=True)
    mesh.uv_layers.new().data.foreach_set("uv", uv.ravel())
    for name in ("branches", "twigs", "branches"):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        shader = m.node_tree.nodes["Principled BSDF"]
        shader.inputs["Roughness"].default_value = 1
        shader.inputs["Specular IOR Level"].default_value = 0
        image = m.node_tree.nodes.new("ShaderNodeTexImage")
        file = FIR / f"textures/fir_sapling_medium_{name}_diff_1k.jpg"
        image.image = bpy.data.images.load(str(file))
        m.node_tree.links.new(image.outputs[0], shader.inputs[0])
        mesh.materials.append(m)
    bpy.context.collection.objects.link(bpy.data.objects.new("Baum", mesh))
    return shoot(size, center, span, side_view)


def spread_color(image):
    """Füllt durchsichtige Stellen mit der nächsten Farbe, sonst bekommen Nadeln dunkle Säume."""
    rgba = np.asarray(image, np.float32) / 255
    solid = rgba[..., 3] > 0.6
    if solid.all():
        return rgba[..., :3]
    rows, cols = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
    near = rgba[rows, cols, :3]
    soft = np.dstack([ndimage.uniform_filter(near[..., c], 9) for c in range(3)])
    return np.where(solid[..., None], rgba[..., :3], soft)


def without_crumbs(image):
    """Entfernt einzelne Nadelzweige, die lose in der Luft hängen."""
    rgba = np.asarray(image).copy()
    parts, count = ndimage.label(rgba[..., 3] > 40, np.ones((3, 3)))
    size = np.bincount(parts.ravel(), minlength=count + 1)
    rgba[(size < size[1:].max() * 0.1)[parts] & (parts > 0)] = 0
    return Image.fromarray(rgba, "RGBA")


def rotated(corners, degrees, scale, lift):
    a = math.radians(degrees)
    turn = np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]])
    return corners @ turn.T * scale + [0, 0, lift]


def bake_textures(fir, trees):
    color = np.zeros((SIZE[1], SIZE[0], 3), np.float32)
    alpha = np.ones((SIZE[1], SIZE[0]), np.float32)

    def put(area, image):
        x0, y0, x1, y1 = area
        image = image.resize((x1 - x0, y1 - y0), Image.LANCZOS)
        color[y0:y1, x0:x1] = spread_color(image)
        alpha[y0:y1, x0:x1] = np.asarray(image)[..., 3] / 255

    fans = []
    for area, (middle, left, right) in zip(FANS, FAN_BRANCHES):
        parts = []
        for k, turn, scale, lift in ((middle, 0, 1, 0), (left, 17, 0.9, -0.1), (right, -17, 0.9, -0.12)):
            corners, uv, material = fir.branch(k)
            parts.append((rotated(corners, turn, scale, lift), uv, material))
        fan = [np.concatenate(p) for p in zip(*parts)]
        fans.append(fan)
        center = (FAN_LENGTH / 2 - 0.05, 0, 5)
        picture = render(*fan, (1024, 768), center, FAN_LENGTH, False)
        put(area, without_crumbs(picture))
    # Ganze Bäume für die Ferne: dieselben Äste, aber mit echten Nadeln.
    wood = np.flatnonzero(fir.material == 0)
    stem = np.setdiff1d(wood, np.concatenate(fir.branches))
    for area, branches in zip(WHOLE, trees):
        squeeze = [1.6, 1.6, TREE_HEIGHT / fir.height]
        parts = [(fir.v[fir.t[stem]] * squeeze, fir.uv[stem], fir.material[stem])]
        for b in branches:
            corners, uv, material = fans[b.fan]
            corners = corners * [1, b.mirror * FAN_STRETCH, 1] * (b.reach / FAN_LENGTH)
            parts.append((corners @ np.array([b.x, b.side, b.up]) + b.base, uv, material))
        corners, uv, material = (np.concatenate(p) for p in zip(*parts))
        width, height = area[2] - area[0], area[3] - area[1]
        center = (0, -20, WHOLE_HEIGHT / 2 - 0.05)
        put(area, render(corners, uv, material, (width * 4, height * 4), center, WHOLE_HEIGHT, True))

    bark = Image.open(FIR / "textures/fir_sapling_medium_branches_diff_1k.jpg").convert("RGBA")
    put(BARK, bark.crop((0, 0, 1024, 512)))
    put(ROCK_AREA, Image.open(ROCKS / "textures/rock_moss_set_02_diff_1k.jpg").convert("RGBA"))
    folder = ROOT / "content/textures"
    picture = Image.fromarray((np.clip(color, 0, 1) * 255).astype(np.uint8))
    picture.save(folder / "nature_color.jpg", quality=88, optimize=True)
    # Nur die linke Hälfte hat durchsichtige Stellen.
    mask = Image.fromarray((np.clip(alpha, 0, 1) * 255).astype(np.uint8)).crop((0, 0, 1024, 1024))
    mask.save(folder / "nature_alpha.jpg", quality=85, optimize=True)


def tuft_picture(parts, height):
    """Mehrere Büschel nebeneinander, von der Seite."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for name in ("grass_medium_01", "grass_medium_02"):
        bpy.ops.import_scene.gltf(filepath=str(SOURCE / name / f"{name}.gltf"))
        material = bpy.data.materials[name]
        nodes, links = material.node_tree.nodes, material.node_tree.links
        shader = nodes["Principled BSDF"]
        for wire in list(shader.inputs["Normal"].links):
            links.remove(wire)
        shader.inputs["Specular IOR Level"].default_value = 0
        mask = nodes.new("ShaderNodeTexImage")
        mask.image = bpy.data.images.load(str(SOURCE / name / f"textures/{name}_alpha_1k.png"))
        mask.image.colorspace_settings.name = "Non-Color"
        links.new(mask.outputs[0], shader.inputs["Alpha"])
    models = {o.name.removeprefix("grass_medium_").removesuffix("_LOD0"): o for o in bpy.data.objects}
    for part, x, depth, scale in parts:
        copy = models[part].copy()
        copy.location = (x, depth, 0)
        copy.scale = (scale,) * 3
        bpy.context.collection.objects.link(copy)
    for model in models.values():
        bpy.data.objects.remove(model)
    size = (1024, round(1024 * height / TUFT_WIDTH))
    return shoot(size, (0, -5, height / 2 - 0.01), TUFT_WIDTH, True)


def frond_pictures():
    """Die zwei längsten Wedel aus der Farntextur, liegend mit dem Fuß links."""
    folder = SOURCE / "fern_02/textures"
    color = Image.open(folder / "fern_02_diff_1k.jpg").convert("RGB")
    alpha = np.asarray(Image.open(folder / "fern_02_alpha_1k.png"), np.float32) / 65535
    parts, _ = ndimage.label(ndimage.binary_dilation(alpha > 0.4, iterations=3))
    boxes = sorted(ndimage.find_objects(parts), key=lambda b: b[0].start - b[0].stop)
    picture = np.dstack([np.asarray(color), (alpha * 255).astype(np.uint8)])
    return [Image.fromarray(picture[box], "RGBA").rotate(-90, expand=True) for box in boxes[:2]]


def bake_grass():
    color = np.zeros((GRASS_SIZE[1], GRASS_SIZE[0], 3), np.float32)
    alpha = np.zeros((GRASS_SIZE[1], GRASS_SIZE[0]), np.float32)
    pictures = [tuft_picture(*tuft) for tuft in zip(TUFTS, TUFT_HEIGHTS)] + frond_pictures()
    for (x0, y0, x1, y1), image in zip(TUFT_AREAS + FROND_AREAS, pictures):
        image = image.resize((x1 - x0, y1 - y0), Image.LANCZOS)
        color[y0:y1, x0:x1] = spread_color(image)
        alpha[y0:y1, x0:x1] = np.asarray(image)[..., 3] / 255
    folder = ROOT / "content/textures"
    Image.fromarray((np.clip(color, 0, 1) * 255).astype(np.uint8)).save(
        folder / "grass_color.jpg", quality=86, optimize=True)
    Image.fromarray((np.clip(alpha, 0, 1) * 255).astype(np.uint8)).save(
        folder / "grass_alpha.jpg", quality=85, optimize=True)


class Builder:
    """Sammelt Dreiecke. Koordinaten wie in Blender: Z oben."""

    def __init__(self):
        self.v, self.n, self.uv, self.c, self.leaf, self.t = [], [], [], [], [], []

    def grid(self, points, normals, uv, shade, leaf=1.0):
        """Gitter aus Reihen und Spalten von Punkten."""
        rows, cols = points.shape[:2]
        first = sum(len(v) for v in self.v)
        self.v.append(points.reshape(-1, 3))
        self.n.append(normals.reshape(-1, 3))
        self.uv.append(uv.reshape(-1, 2))
        self.c.append(shade.reshape(-1))
        self.leaf.append(np.full(rows * cols, leaf))
        for r in range(rows - 1):
            for c in range(cols - 1):
                a = first + r * cols + c
                self.t += [(a, a + 1, a + cols + 1), (a, a + cols + 1, a + cols)]

    def mesh(self, name):
        lists = (self.v, self.n, self.uv, self.c, self.leaf)
        v, n, uv, c, leaf = (np.concatenate(x) for x in lists)
        return make_mesh(name, v, np.array(self.t), n, uv, np.repeat(c[:, None], 3, 1), leaf)


def make_mesh(name, v, t, n, uv, color, leaf):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(v.tolist(), [], t.tolist())
    loops = np.asarray(t).ravel()
    mesh.uv_layers.new().data.foreach_set("uv", uv[loops].astype(np.float32).ravel())
    # Alpha: 1 = Nadeln, die Licht durchlassen, 0,5 = Holz und Stein.
    rgba = np.c_[color, 0.5 + 0.5 * leaf].astype(np.float32)
    mesh.color_attributes.new("Color", "FLOAT_COLOR", "POINT").data.foreach_set("color", rgba.ravel())
    n = n / np.linalg.norm(n, axis=1, keepdims=True)
    mesh.normals_split_custom_set_from_vertices(n.tolist())
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def area_uv(area, u, v, size=SIZE):
    """Lage im Bildausschnitt: u nach rechts, v nach oben, beide 0..1."""
    x0, y0, x1, y1 = area
    margin = 1.5
    x = x0 + margin + (x1 - x0 - 2 * margin) * np.asarray(u)
    y = y1 - margin - (y1 - y0 - 2 * margin) * np.asarray(v)
    return np.stack(np.broadcast_arrays(x / size[0], 1 - y / size[1]), -1)


class Branch:
    """Ein Astfächer am Baum: Fuß, Richtung, Länge und welches Bild."""

    def __init__(self, rng, height, turn, slope, reach):
        self.base = np.array([0, 0, height])
        self.x = np.array([math.cos(turn) * math.cos(slope), math.sin(turn) * math.cos(slope), math.sin(slope)])
        flat = np.cross([0, 0, 1], self.x)
        flat /= np.linalg.norm(flat)
        up = np.cross(self.x, flat)
        roll = rng.uniform(-0.3, 0.3)
        self.side = flat * math.cos(roll) + up * math.sin(roll)
        self.up = np.cross(self.x, self.side)
        self.reach = reach
        self.fan = int(rng.integers(len(FANS)))
        self.mirror = 1 if rng.random() < 0.5 else -1


def grow(seed, levels, radius, start):
    """Verteilt die Äste in Etagen, unten hängend und lang, oben steil und kurz."""
    rng = np.random.default_rng(seed)
    out = []
    turn = 0.0
    for level in range(levels):
        # 0 = unterste Etage, 1 = Spitze. Oben liegen die Etagen enger.
        h = 1 - (1 - level / (levels - 1)) ** 1.25
        height = TREE_HEIGHT * (start + (0.955 - start) * h)
        count = 5 if h < 0.35 else 4 if h < 0.8 else 3
        for k in range(count):
            angle = turn + math.tau * k / count + rng.uniform(-0.25, 0.25)
            reach = (0.34 + (radius - 0.34) * (1 - h) ** 0.85) * rng.uniform(0.82, 1.15)
            slope = np.interp(h, [0, 0.5, 0.85, 1], [-0.22, 0.02, 0.45, 0.95]) + rng.uniform(-0.1, 0.1)
            lift = rng.uniform(-0.18, 0.18) * (1 - h)
            # Der Fächer beginnt im Bild mit kahlem Holz, deshalb ist er länger als die Krone breit.
            out.append(Branch(rng, height + lift, angle, slope, reach * 1.12))
        turn += 0.9
    return out


def tree_mesh(name, branches, radius):
    out = Builder()
    rings = np.array([-0.05, 0.02, 0.2, 0.45, 0.7, 0.98])
    around = np.linspace(0, math.tau, 8)
    thick = np.interp(rings, [-0.05, 0.02, 0.98], [0.2, 0.145, 0.012])
    p = np.empty((len(rings), 8, 3))
    p[..., 0] = thick[:, None] * np.cos(around)
    p[..., 1] = thick[:, None] * np.sin(around)
    p[..., 2] = rings[:, None] * TREE_HEIGHT
    normals = np.broadcast_to(np.c_[np.cos(around), np.sin(around), np.zeros(8)], p.shape)
    v = np.arange(len(rings)) % 2
    uv = area_uv(BARK, np.tile(np.linspace(0, 1, 8), (len(rings), 1)), np.repeat(v[:, None], 8, 1))
    shade = np.repeat(np.interp(rings, [0, 0.25, 1], [1.0, 0.7, 0.5])[:, None], 8, 1)
    out.grid(p, normals, uv, shade, leaf=0.0)

    for b in branches:
        area = FANS[b.fan]
        # Je Ast ein liegender Fächer, bei langen dazu ein schmaler, aufrechter für den Blick
        # von der Seite.
        cards = [(b.side * b.mirror, b.up, 1.0)]
        if b.reach > 0.9:
            cards.append((b.up, b.side, 0.5))
        for side, face, wide in cards:
            along = np.array([0.0, 0.55, 1.0])
            across = np.array([-0.5, 0.5])
            half = b.reach * FAN_WIDTH / FAN_LENGTH * wide * FAN_STRETCH
            sag = np.array([0, 0.03, -0.05]) * b.reach
            q = (
                b.base
                + along[:, None, None] * b.reach * b.x
                + across[None, :, None] * half * side
                + sag[:, None, None] * [0, 0, 1]
            )
            # Weiche Beleuchtung: Die Krone leuchtet wie ein Körper, nicht wie einzelne Flächen.
            normals = q * [1, 1, 0] / radius + [0, 0, 0.55] + face * np.sign(face[2] + 1e-6) * 0.35
            out_share = np.hypot(q[..., 0], q[..., 1]) / radius
            inside = np.interp(out_share, [0, 0.7], [0.5, 1.0])
            top = np.interp(q[..., 2] / TREE_HEIGHT, [0.1, 0.8], [0.75, 1.0])
            shade = np.maximum(inside, np.interp(q[..., 2] / TREE_HEIGHT, [0.6, 1], [0, 1])) * top
            u = np.repeat(along[:, None], 2, 1)
            w = np.tile(across + 0.5, (3, 1))
            out.grid(q, normals, area_uv(area, u, w), shade)
    return out.mesh(name)


def far_mesh(name, area):
    """Der ganze Baum auf drei gekreuzten Flächen."""
    out = Builder()
    half = WHOLE_HEIGHT * (area[2] - area[0]) / (area[3] - area[1]) / 2
    for turn in (0.2, 0.2 + math.pi / 3, 0.2 + 2 * math.pi / 3):
        side = np.array([math.cos(turn), math.sin(turn), 0])
        x = np.array([-1.0, 0.0, 1.0])
        z = np.array([0.0, 0.5, 1.0])
        p = x[None, :, None] * half * side + (z[:, None, None] * WHOLE_HEIGHT - 0.05) * [0, 0, 1]
        normals = x[None, :, None] * side + [0, 0, 0.5] + np.zeros_like(p)
        uv = area_uv(area, np.tile((x + 1) / 2, (3, 1)), np.repeat(z[:, None], 3, 1))
        out.grid(p, normals, uv, np.full((3, 3), 0.85))
    return out.mesh(name)


def tuft_mesh(name, area, height):
    """Grasbüschel auf drei Flächen im Dreieck. Gekreuzt sähe man von oben einen Stern."""
    out = Builder()
    for turn, lean, shift in ((0.1, 0.10, -0.2), (2.3, 0.16, -0.14), (4.1, 0.07, -0.24)):
        side = np.array([math.cos(turn), math.sin(turn), 0])
        away = np.array([-math.sin(turn), math.cos(turn), 0])
        x, z = np.array([-0.5, 0.5]), np.array([0.0, 1.0])
        p = (
            x[None, :, None] * TUFT_WIDTH * side
            + (z[:, None, None] * height - 0.03) * [0, 0, 1]
            + (shift + z[:, None, None] * lean) * away
            + shift * 0.4 * side
        )
        # Fast senkrechte Normalen: Das Gras ist so hell wie der Boden, auf dem es steht.
        normals = [0, 0, 1.0] + x[None, :, None] * 0.5 * side + np.zeros_like(p)
        uv = area_uv(area, np.tile(x + 0.5, (2, 1)), np.repeat(z[:, None], 2, 1), GRASS_SIZE)
        out.grid(p, normals, uv, np.repeat(np.array([[0.5], [1.0]]), 2, 1))
    return out.mesh(name)


def fern_mesh(name, seed, count, reach, height):
    """Farn aus Wedeln, die nach außen steigen und sich an der Spitze neigen."""
    rng = np.random.default_rng(seed)
    out = Builder()
    along = np.array([0.0, 0.3, 0.65, 1.0])
    for k in range(count):
        turn = math.tau * (k + rng.uniform(-0.25, 0.25)) / count
        far, high = reach * rng.uniform(0.75, 1.1), height * rng.uniform(0.75, 1.25)
        front = np.array([math.cos(turn), math.sin(turn), 0])
        side = np.array([-math.sin(turn), math.cos(turn), rng.uniform(-0.3, 0.3)])
        rise = high * (2.6 * along - 1.9 * along**2)
        middle = along[:, None] * far * front + rise[:, None] * [0, 0, 1]
        across = np.array([-0.5, 0.5])
        p = middle[:, None, :] + across[None, :, None] * far * 0.3 * side
        steep = np.gradient(rise, along * far)
        normals = np.repeat((np.array([0, 0, 1.0]) - 0.5 * steep[:, None] * front)[:, None, :], 2, 1)
        uv = area_uv(FROND_AREAS[k % 2], np.repeat(along[:, None], 2, 1), np.tile(across + 0.5, (4, 1)), GRASS_SIZE)
        out.grid(p, normals, uv, np.repeat(np.interp(along, [0, 0.6], [0.4, 1.0])[:, None], 2, 1))
    return out.mesh(name)


def rock_meshes():
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(ROCKS / "rock_moss_set_02.gltf"))
    x0, y0, x1, y1 = ROCK_AREA
    sources = sorted((o for o in set(bpy.data.objects) - before if o.type == "MESH"), key=lambda o: o.name)
    for i, source in enumerate(sources):
        bpy.context.view_layer.objects.active = source
        modifier = source.modifiers.new("Weniger", "DECIMATE")
        modifier.ratio = ROCK_FACES / len(source.data.polygons)
        source.data = bpy.data.meshes.new_from_object(source.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        source.modifiers.clear()
        mesh = source.data
        mesh.calc_loop_triangles()
        matrix = np.array(source.matrix_world)
        v = np.array([p.co for p in mesh.vertices]) @ matrix[:3, :3].T
        normal = np.array([p.normal for p in mesh.vertices]) @ matrix[:3, :3].T
        uv = np.array([p.uv for p in mesh.uv_layers[0].data])
        # Jede Kombination aus Punkt und Texturlage einmal, sonst reißen die Nähte.
        loops = np.array([t.loops for t in mesh.loop_triangles]).ravel()
        vertex = np.array([l.vertex_index for l in mesh.loops])
        keys = np.c_[vertex[loops], np.round(uv[loops] * 8192)]
        keys, first, t = np.unique(keys, axis=0, return_index=True, return_inverse=True)
        v, normal, uv = v[vertex[loops[first]]], normal[vertex[loops[first]]], uv[loops[first]]
        # Mitte in den Ursprung, größte Ausdehnung in der Ebene = 1 m.
        low, high = v.min(0), v.max(0)
        v = (v - [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, 0]) / max(high[0] - low[0], high[1] - low[1])
        uv = np.c_[(x0 + uv[:, 0] * (x1 - x0)) / SIZE[0], 1 - (y0 + (1 - uv[:, 1]) * (y1 - y0)) / SIZE[1]]
        ground = np.interp(v[:, 2], [0.0, 0.2], [0.65, 1.0])
        make_mesh(f"rock_{i}", v, t.reshape(-1, 3), normal, uv, np.repeat(ground[:, None], 3, 1), np.zeros(len(v)))
        bpy.data.objects.remove(source)


def main():
    trees = [grow(i, *shape) for i, shape in enumerate(TREES)]
    bake_textures(Fir("a"), trees)
    bake_grass()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for i, (branches, (_, radius, _)) in enumerate(zip(trees, TREES)):
        tree_mesh(f"tree_{i}", branches, radius)
        far_mesh(f"far_{i}", WHOLE[i])
    for i, (area, height) in enumerate(zip(TUFT_AREAS, TUFT_HEIGHTS)):
        tuft_mesh(f"grass_{i}", area, height)
    fern_mesh("fern_0", 1, 9, 0.72, 0.42)
    fern_mesh("fern_1", 2, 7, 0.6, 0.5)
    rock_meshes()
    for obj in bpy.data.objects:
        if obj.type != "MESH":
            bpy.data.objects.remove(obj)
        else:
            print(obj.name, len(obj.data.vertices), "Punkte", len(obj.data.polygons), "Dreiecke",
                  "Höhe", round(max(v.co.z for v in obj.data.vertices), 2))
    path = ROOT / "content/models/nature.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        export_materials="NONE",
        export_vertex_color="ACTIVE",
        export_all_vertex_colors=False,
        export_animations=False,
    )
    textures = ROOT / "content/textures"
    for file in (path, *textures.glob("nature_*.jpg"), *textures.glob("grass_*.jpg")):
        print(file.name, file.stat().st_size // 1000, "KB")


main()
# Blender stürzt als Modul beim Aufräumen ab, alles ist hier schon geschrieben.
sys.stdout.flush()
os._exit(0)
