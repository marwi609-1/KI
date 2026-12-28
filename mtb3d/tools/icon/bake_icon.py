"""Zeichnet das App-Symbol für den Home-Bildschirm nach web/icons/.

Aufruf aus mtb3d/:  python tools/icon/bake_icon.py   (braucht Pillow)
Alles ist selbst gezeichnet, keine fremden Vorlagen. Das Motiv bleibt in der Mitte, damit runde
Masken nichts abschneiden.
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 512
SCALE = 4  # größer zeichnen und verkleinern, das glättet die Kanten
OUT = Path("web/icons")

SKY_TOP, SKY_LOW = (31, 58, 96), (255, 178, 92)
FAR, NEAR, TRAIL = (62, 84, 112), (24, 35, 52), (240, 135, 42)
WHITE = (255, 250, 240)


def draw() -> Image.Image:
    n = SIZE * SCALE
    image = Image.new("RGB", (n, n))
    pen = ImageDraw.Draw(image)
    for y in range(n):
        t = min(1.0, y / (0.68 * n))
        pen.line([(0, y), (n, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(SKY_TOP, SKY_LOW)))

    def points(*xy):
        return [(x * n / 100, y * n / 100) for x, y in xy]

    pen.polygon(points((0, 58), (17, 38), (29, 50), (50, 20), (70, 47), (82, 37), (100, 56), (100, 100), (0, 100)), fill=FAR)
    pen.polygon(points((50, 20), (59, 32), (53, 30), (49, 35), (44, 29)), fill=WHITE)
    pen.polygon(points((0, 74), (100, 60), (100, 100), (0, 100)), fill=NEAR)
    pen.polygon(points((0, 74), (100, 60), (100, 64), (0, 78.5)), fill=TRAIL)

    # Laufrad auf dem Trail
    cx, cy, r = 0.5 * n, 0.52 * n, 0.17 * n
    pen.ellipse([cx - r, cy - r, cx + r, cy + r], outline=NEAR, width=round(0.045 * n))
    rim = r - 0.045 * n
    pen.ellipse([cx - rim, cy - rim, cx + rim, cy + rim], outline=WHITE, width=round(0.012 * n))
    for k in range(8):
        a = math.tau * (k + 0.5) / 8
        pen.line([(cx, cy), (cx + rim * math.cos(a), cy + rim * math.sin(a))], fill=WHITE, width=round(0.008 * n))
    hub = 0.03 * n
    pen.ellipse([cx - hub, cy - hub, cx + hub, cy + hub], fill=TRAIL)
    return image


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    image = draw()
    for size in (180, 192, 512):
        image.resize((size, size), Image.LANCZOS).save(OUT / f"icon-{size}.png", optimize=True)


if __name__ == "__main__":
    main()
