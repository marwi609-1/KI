"""Zeichnet die Schilder am Ziel: Banden, Zielbanner und Flaggen als eine Textur.

Der Spielname kommt aus `crates/game/src/main.rs`. Nach einer Umbenennung neu ausführen.
Die Aufteilung (1024 x 1024) steht auch in `crates/game/src/finish.rs`.

Aufruf aus mtb3d/: uv run --with pillow tools/signs/bake_signs.py
"""

import re
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
FONT = ROOT / "content/fonts/FiraSans-SemiBold-subset.ttf"
ORANGE, NAVY, WHITE, BLACK = (226, 78, 20), (14, 42, 74), (245, 243, 238), (20, 20, 22)


def fitted(draw, box, lines, color, gap=0.12):
    """Schreibt die Zeilen so groß wie möglich mittig in den Rahmen."""
    x0, y0, x1, y1 = box
    size = 400
    while True:
        font = ImageFont.truetype(str(FONT), size)
        boxes = [draw.textbbox((0, 0), line, font=font) for line in lines]
        heights = [b[3] - b[1] for b in boxes]
        total = sum(heights) + gap * size * (len(lines) - 1)
        if max(b[2] - b[0] for b in boxes) <= x1 - x0 and total <= y1 - y0:
            break
        size -= 2
    y = (y0 + y1 - total) / 2
    for line, b, h in zip(lines, boxes, heights):
        draw.text(((x0 + x1 - b[2] + b[0]) / 2 - b[0], y - b[1]), line, font=font, fill=color)
        y += h + gap * size


def checker(draw, box, cell):
    x0, y0, x1, y1 = box
    for y in range(y0, y1, cell):
        for x in range(x0, x1, cell):
            odd = ((x - x0) // cell + (y - y0) // cell) % 2
            draw.rectangle((x, y, x + cell - 1, y + cell - 1), fill=BLACK if odd else WHITE)


def main():
    source = (ROOT / "crates/game/src/main.rs").read_text()
    title = re.search(r'GAME_TITLE: &str = "(.+?)";', source)[1]
    image = Image.new("RGB", (1024, 1024), WHITE)
    draw = ImageDraw.Draw(image)
    # Zwei Banden, je 1024 x 256.
    for y, ground, stripe in ((0, NAVY, ORANGE), (256, ORANGE, NAVY)):
        draw.rectangle((0, y, 1023, y + 255), fill=ground)
        draw.rectangle((0, y + 216, 1023, y + 255), fill=stripe)
        fitted(draw, (40, y + 24, 984, y + 200), [title], WHITE)
    # Zielbanner, 1024 x 256.
    draw.rectangle((0, 512, 1023, 767), fill=WHITE)
    checker(draw, (0, 512, 192, 768), 64)
    checker(draw, (832, 512, 1024, 768), 64)
    fitted(draw, (220, 540, 804, 740), ["ZIEL"], BLACK)
    # Zwei Flaggen, je 384 x 256, ein Wort je Zeile.
    for x, ground in ((0, ORANGE), (384, NAVY)):
        draw.rectangle((x, 768, x + 383, 1023), fill=ground)
        fitted(draw, (x + 22, 784, x + 362, 1008), title.split(), WHITE)
    # Karos für die Ziellinie (128 x 256), rechts daneben reines Weiß für alles Einfarbige.
    checker(draw, (768, 768, 896, 1024), 64)
    draw.rectangle((896, 768, 1023, 1023), fill=(255, 255, 255))
    path = ROOT / "content/textures/signs.jpg"
    image.save(path, quality=88, subsampling=0, optimize=True)
    print(path.name, title, path.stat().st_size // 1000, "KB")


main()
