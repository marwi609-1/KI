"""Rechnet ein HDRI in die drei Himmelsdateien des Spiels um.

WebGL2 kann das nicht zur Laufzeit (kein Compute), deshalb offline:
- sky.jpg       Himmel als 6 gestapelte Würfelseiten, 8 Bit
- diffuse.ktx2  Umgebungslicht, diffus (32², RGB9E5, zstd)
- specular.ktx2 Umgebungslicht, glänzend, je Mip-Stufe rauer (128², RGB9E5, zstd)
- env.json      Sonnenrichtung, Helligkeitsfaktor des Himmels, Dunstfarbe (linear)

Am Horizont geht der Himmel in eine einheitliche Dunstfarbe über. Der Nebel im Spiel nutzt
dieselbe Farbe, sonst steht das Panorama des HDRI als dunkle Kante hinter dem Gelände.

Aufruf (Python ab 3.14 wegen compression.zstd):
    uv run --python 3.15 --with numpy --with pillow tools/env/bake_env.py <hdri.hdr> <zielordner>
"""

import json
import struct
import sys
from compression import zstd
from pathlib import Path

import numpy as np
from PIL import Image

SKY_SIZE, SPEC_SIZE, SPEC_LEVELS, DIFF_SIZE = 512, 128, 6, 32
# Höhenwinkel in Grad: darunter nur Dunst, darüber nur Himmel.
HAZE_FULL, HAZE_NONE = 9.0, 30.0


def read_hdr(path):
    """Liest Radiance-RGBE (RLE) als float32-Feld (Höhe, Breite, 3)."""
    data = Path(path).read_bytes()
    pos = data.index(b"\n\n") + 2
    end = data.index(b"\n", pos)
    dims = data[pos:end].split()
    if dims[0] != b"-Y" or dims[2] != b"+X":
        raise ValueError(f"Ausrichtung nicht unterstützt: {dims}")
    h, w = int(dims[1]), int(dims[3])
    if h * w > 8192 * 4096:
        raise ValueError("HDRI zu groß")
    pos = end + 1
    out = np.empty((h, 4, w), np.uint8)
    for y in range(h):
        if data[pos : pos + 2] != b"\x02\x02" or (data[pos + 2] << 8 | data[pos + 3]) != w:
            raise ValueError("nur RLE-kodierte Zeilen werden unterstützt")
        pos += 4
        for c in range(4):
            x = 0
            while x < w:
                n = data[pos]
                if n > 128:
                    out[y, c, x : x + n - 128] = data[pos + 1]
                    x, pos = x + n - 128, pos + 2
                else:
                    out[y, c, x : x + n] = np.frombuffer(data, np.uint8, n, pos + 1)
                    x, pos = x + n, pos + 1 + n
    rgbe = out.transpose(0, 2, 1).astype(np.float32)
    scale = np.where(rgbe[..., 3:] > 0, np.exp2(rgbe[..., 3:] - 136.0), 0.0)
    return (rgbe[..., :3] * scale).astype(np.float32)


def equirect_dirs(h, w):
    """Weltrichtungen je Bildpunkt: Y oben, −Z in Bildmitte, nach rechts = nach Osten."""
    theta = (np.arange(h) + 0.5) / h * np.pi
    phi = ((np.arange(w) + 0.5) / w - 0.5) * 2 * np.pi
    t, p = np.meshgrid(theta, phi, indexing="ij")
    return np.stack([np.sin(t) * np.sin(p), np.cos(t), -np.sin(t) * np.cos(p)], -1).astype(np.float32)


def cube_dirs(size):
    """Weltrichtungen der Würfelseiten +X −X +Y −Y +Z −Z. Bevy liest Würfel mit gespiegeltem Z."""
    c = (np.arange(size) + 0.5) / size * 2 - 1
    v, u = np.meshgrid(c, c, indexing="ij")
    o = np.ones_like(u)
    faces = [(o, -v, -u), (-o, -v, u), (u, o, v), (u, -o, -v), (u, -v, o), (-u, -v, -o)]
    d = np.stack([np.stack([x, y, -z], -1) for x, y, z in faces])
    return (d / np.linalg.norm(d, axis=-1, keepdims=True)).astype(np.float32)


def sample(img, d):
    """Bilineare Abtastung des Panoramas in Richtung d."""
    h, w, _ = img.shape
    x = (np.arctan2(d[..., 0], -d[..., 2]) / (2 * np.pi) + 0.5) * w - 0.5
    y = np.arccos(np.clip(d[..., 1], -1, 1)) / np.pi * h - 0.5
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = (x - x0)[..., None], (y - y0)[..., None]
    y0c, y1c = np.clip(y0, 0, h - 1), np.clip(y0 + 1, 0, h - 1)
    a = img[y0c, x0 % w] * (1 - fx) + img[y0c, (x0 + 1) % w] * fx
    b = img[y1c, x0 % w] * (1 - fx) + img[y1c, (x0 + 1) % w] * fx
    return a * (1 - fy) + b * fy


def shrink(img, h):
    k = img.shape[0] // h
    return img.reshape(h, k, img.shape[1] // k, k, 3).mean((1, 3))


def convolve(dirs, src_dirs, src, weight):
    """Gewichtetes Mittel der Quelle je Zielrichtung, in Blöcken gegen Speicherspitzen."""
    flat = dirs.reshape(-1, 3)
    out = np.empty_like(flat)
    for i in range(0, len(flat), 1024):
        n = flat[i : i + 1024]
        w = weight(np.clip(n @ src_dirs.T, -1, 1))
        out[i : i + 1024] = (w @ src) / np.maximum(w.sum(1, keepdims=True), 1e-9)
    return out.reshape(dirs.shape)


def rgb9e5(rgb):
    rgb = np.clip(rgb, 0, 65408.0)
    m = np.maximum(rgb.max(-1), 1e-9)
    e = np.maximum(-16, np.floor(np.log2(m))) + 16
    e = np.where(np.floor(m / np.exp2(e - 24) + 0.5) == 512, e + 1, e)
    q = np.floor(rgb / np.exp2(e - 24)[..., None] + 0.5).astype(np.uint32)
    return (q[..., 0] | q[..., 1] << 9 | q[..., 2] << 18 | e.astype(np.uint32) << 27).astype("<u4")


def write_ktx2(path, levels):
    """Würfeltextur als KTX2, Format E5B9G9R9_UFLOAT_PACK32, je Stufe zstd-komprimiert."""
    size = levels[0].shape[1]
    raw = [rgb9e5(l).tobytes() for l in levels]
    comp = [zstd.compress(r, 19) for r in raw]
    samples = b""
    for ch, off in ((0, 0), (1, 9), (2, 18)):
        samples += struct.pack("<HBBIII", off, 8, ch, 0, 0, 8448)
        samples += struct.pack("<HBBIII", 27, 4, ch | 0x20, 0, 15, 31)
    block = struct.pack("<IHHBBBB4B8B", 0, 2, 24 + len(samples), 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    dfd = struct.pack("<I", 4 + len(block) + len(samples)) + block + samples
    index_at = 80
    dfd_at = index_at + 24 * len(levels)
    pos = dfd_at + len(dfd)
    places = [None] * len(levels)
    body = b""
    for i in reversed(range(len(levels))):  # kleinste Stufe zuerst
        places[i] = (pos + len(body), len(comp[i]), len(raw[i]))
        body += comp[i]
    head = b"\xabKTX 20\xbb\r\n\x1a\n"
    head += struct.pack("<9I", 123, 4, size, size, 0, 0, 6, len(levels), 2)
    head += struct.pack("<4I2Q", dfd_at, len(dfd), 0, 0, 0, 0)
    head += b"".join(struct.pack("<3Q", *p) for p in places)
    Path(path).write_bytes(head + dfd + body)


def main():
    src_path, out = sys.argv[1], Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    img = read_hdr(src_path)
    lum = img @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    dirs = equirect_dirs(*lum.shape)
    bright = lum >= np.quantile(lum, 0.99995)
    sun = (dirs[bright] * lum[bright][:, None]).sum(0)
    sun /= np.linalg.norm(sun)
    # Die Sonne selbst liefert das gerichtete Licht, im Umgebungslicht würde sie doppelt zählen.
    limit = float(np.quantile(lum, 0.99))
    img *= np.minimum(1.0, limit / np.maximum(lum, 1e-9))[..., None]

    sky = sample(img, cube_dirs(SKY_SIZE))
    white = float(np.quantile(sky.max(-1), 0.995))
    elevation = np.degrees(np.arcsin(np.clip(dirs[..., 1], -1, 1)))
    band = (elevation > 12) & (elevation < 35)
    open_sky = band & (lum > np.quantile(lum[band], 0.4))
    haze = np.clip(np.median(img[open_sky], 0) / white * 1.15, 0, 1)
    e = np.degrees(np.arcsin(cube_dirs(SKY_SIZE)[..., 1:2]))
    k = np.clip((e - HAZE_FULL) / (HAZE_NONE - HAZE_FULL), 0, 1)
    k = k * k * (3 - 2 * k)
    s = np.clip(sky / white, 0, 1) * k + haze * (1 - k)
    srgb = np.where(s <= 0.0031308, s * 12.92, 1.055 * s ** (1 / 2.4) - 0.055)
    Image.fromarray((srgb.reshape(-1, SKY_SIZE, 3) * 255 + 0.5).astype(np.uint8)).save(
        out / "sky.jpg", quality=88, subsampling=0, optimize=True
    )

    small = shrink(img, 64)
    sd = equirect_dirs(64, 128)
    area = np.sqrt(np.clip(1 - sd[..., 1] ** 2, 0, 1)).reshape(-1)
    sd, sc = sd.reshape(-1, 3), small.reshape(-1, 3)
    diffuse = convolve(cube_dirs(DIFF_SIZE), sd, sc, lambda c: np.clip(c, 0, 1) * area)
    write_ktx2(out / "diffuse.ktx2", [diffuse])

    levels = [sample(shrink(img, 128), cube_dirs(SPEC_SIZE))]
    for i in range(1, SPEC_LEVELS):
        a2 = (i / (SPEC_LEVELS - 1)) ** 4

        def ggx(c, a2=a2):
            nh2 = (1 + c) / 2  # n = v: Halbvektor liegt auf halbem Winkel
            return np.clip(c, 0, 1) * area / (nh2 * (a2 - 1) + 1) ** 2

        levels.append(convolve(cube_dirs(SPEC_SIZE >> i), sd, sc, ggx))
    write_ktx2(out / "specular.ktx2", levels)

    info = {"sun_direction": [round(float(v), 4) for v in sun], "sky_scale": round(white, 4),
            "haze_linear": [round(float(v), 4) for v in haze]}
    (out / "env.json").write_text(json.dumps(info) + "\n")
    print(info, {f.name: f.stat().st_size for f in sorted(out.iterdir())})


if __name__ == "__main__":
    main()
