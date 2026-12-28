"""Zeichnet die Textur der Starthütte: oben das Startbanner, darunter sieben Holzbretter.

Alles ist gerechnet, ohne fremde Bilder. Die Aufteilung (1024 x 1024) steht auch in
`crates/game/src/start.rs`: Banner 0 bis 256, danach Bretter zu je 109 Pixeln.

Aufruf aus mtb3d/: uv run --with pillow --with numpy tools/start/bake_start.py
"""

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
FONT = ROOT / "content/fonts/FiraSans-SemiBold-subset.ttf"
SIZE, TOP, BOARDS = 1024, 256, 7
HEIGHT = (SIZE - TOP) // BOARDS
WHITE, BLACK = (245, 243, 238), (20, 20, 22)


def noise(rng, height, width, cells_y, cells_x):
    """Weiches Rauschen von −1 bis 1."""
    grid = Image.fromarray(rng.uniform(-1, 1, (cells_y, cells_x)).astype(np.float32), mode="F")
    return np.asarray(grid.resize((width, height), Image.BICUBIC))


def board(rng):
    """Ein Brett aus Fichte, leicht vergraut: Jahresringe, Fasern, Äste, dunkle Kanten."""
    y, x = np.mgrid[0:HEIGHT, 0:SIZE].astype(np.float32)
    bend = noise(rng, HEIGHT, SIZE, 3, 7) * 9
    knots = np.zeros_like(x)
    for _ in range(rng.integers(1, 4)):
        kx, ky = rng.uniform(60, SIZE - 60), rng.uniform(18, HEIGHT - 18)
        size = rng.uniform(5, 10)
        far = np.hypot((x - kx) / 2.0, y - ky) / size
        # Die Ringe weichen dem Ast aus.
        bend += np.sign(y - ky) * size * 1.6 * np.exp(-((far / 2.2) ** 2))
        knots = np.maximum(knots, np.clip(1.5 - far, 0, 1))
    rings = 0.5 + 0.5 * np.sin((y + bend + rng.uniform(0, 50)) * rng.uniform(0.38, 0.6))
    fibre = noise(rng, HEIGHT, SIZE, HEIGHT, 26) * 0.6 + noise(rng, HEIGHT, SIZE, HEIGHT // 2, 90) * 0.4
    stain = noise(rng, HEIGHT, SIZE, 2, 9)
    light = 0.80 + 0.13 * rings**2 + 0.10 * fibre + 0.07 * stain
    light *= 1 - 0.55 * knots
    edge = np.minimum(y, HEIGHT - 1 - y)
    light *= 0.45 + 0.55 * np.clip(edge / 5, 0, 1)
    tone = np.array([186, 146, 102]) * rng.uniform(0.86, 1.06)
    grey = np.array([158, 146, 130]) * rng.uniform(0.9, 1.05)
    mix = np.clip(0.38 + 0.25 * stain + 0.15 * fibre, 0, 1)[..., None]
    return (tone * (1 - mix) + grey * mix) * light[..., None]


def main():
    rng = np.random.default_rng(7)
    pixels = np.zeros((SIZE, SIZE, 3), np.float32)
    pixels[TOP:] = np.concatenate([board(rng) for _ in range(BOARDS)] + [np.full((SIZE, SIZE, 3), 120)])[
        : SIZE - TOP
    ]
    image = Image.fromarray(np.clip(pixels, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, SIZE - 1, TOP - 1), fill=WHITE)
    for x in [*range(0, 192, 64), *range(832, SIZE, 64)]:
        for y in range(0, TOP, 64):
            if (x + y) // 64 % 2:
                draw.rectangle((x, y, x + 63, y + 63), fill=BLACK)
    font = ImageFont.truetype(str(FONT), 218)
    x0, y0, x1, y1 = draw.textbbox((0, 0), "START", font=font)
    draw.text(((SIZE - x0 - x1) / 2, (TOP - y0 - y1) / 2), "START", font=font, fill=BLACK)
    path = ROOT / "content/textures/start.jpg"
    image.save(path, quality=86, optimize=True)
    print(path.name, path.stat().st_size // 1000, "KB")


main()
