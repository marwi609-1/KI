"""Baut aus Poly-Haven-Texturen (1k, JPEG) die beiden Bodendateien des Spiels.

Vier Schichten übereinander, von oben: Erde, Steine, Laub und Nadeln, Moos.
  ground_color.jpg   Farbe, Umgebungsverdeckung eingerechnet
  ground_shape.jpg   Rot/Grün = Normale (OpenGL), Blau = Höhe für die Übergänge

Aufruf: uv run --with pillow --with numpy tools/textures/bake_ground.py <Quellordner> <Zielordner>
Quellordner: je Schicht <name>_Diffuse.jpg, _nor_gl.jpg, _arm.jpg, _Displacement.jpg.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
# Name bei Poly Haven, Zielhelligkeit (Mittel der Farbe, sRGB 0..255), Sättigung, Tönung
LAYERS = [
    ("forrest_ground_03", 98, 0.8, (1.0, 0.97, 0.92)),
    ("rocky_trail", 100, 0.8, (1.0, 0.98, 0.95)),
    ("forest_leaves_04", 70, 0.6, (1.0, 0.97, 0.9)),
    ("forrest_ground_01", 62, 0.7, (0.98, 1.0, 0.72)),
]


def load(path):
    image = Image.open(path).convert("RGB").resize((SIZE, SIZE), Image.LANCZOS)
    return np.asarray(image, dtype=np.float32) / 255.0


def main(source, target):
    colors, shapes = [], []
    for name, brightness, saturation, tint in LAYERS:
        color = load(source / f"{name}_Diffuse.jpg")
        occlusion = load(source / f"{name}_arm.jpg")[..., :1]
        # Große Helligkeitsflecken entfernen, sonst sieht man in der Ferne die Kacheln.
        gray = Image.fromarray((color.mean(axis=2) * 255).astype(np.uint8))
        small = gray.resize((8, 8), Image.BOX)
        tiled = Image.new("L", (24, 24))
        for i in range(9):
            tiled.paste(small, (i % 3 * 8, i // 3 * 8))
        big = tiled.resize((SIZE * 3, SIZE * 3), Image.BICUBIC)
        blur = np.asarray(big.crop((SIZE, SIZE, SIZE * 2, SIZE * 2)), dtype=np.float32) / 255.0
        color = color * (blur.mean() / np.maximum(blur, 0.05))[..., None] ** 0.8
        luma = color.mean(axis=2, keepdims=True)
        color = luma + (color - luma) * saturation
        color = color * np.array(tint, dtype=np.float32)
        color *= 0.45 + 0.55 * occlusion
        color *= brightness / 255.0 / color.mean()
        colors.append(color)

        normal = load(source / f"{name}_nor_gl.jpg")
        height = load(source / f"{name}_Displacement.jpg")[..., :1]
        low, high = np.percentile(height, [1, 99])
        height = np.clip((height - low) / (high - low), 0.0, 1.0)
        shapes.append(np.concatenate([normal[..., :2], height], axis=2))
    for file, parts, quality in (("color", colors, 74), ("shape", shapes, 70)):
        data = (np.clip(np.concatenate(parts), 0, 1) * 255 + 0.5).astype(np.uint8)
        path = target / f"ground_{file}.jpg"
        # Ohne Farbunterabtastung: In der Formdatei sind die Kanäle keine Farben.
        sub = 0 if file == "shape" else 2
        Image.fromarray(data).save(path, quality=quality, subsampling=sub, optimize=True)
        print(path.name, path.stat().st_size // 1000, "KB")


main(Path(sys.argv[1]), Path(sys.argv[2]))
