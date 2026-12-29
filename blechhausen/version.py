#!/usr/bin/env python3
"""Trägt die Version in sw.js ein, damit installierte Apps ein Update bemerken.

python3 version.py          Version neu berechnen und eintragen
python3 version.py --check  nur prüfen (Exit 1, wenn sie nicht stimmt)
"""
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SW = ROOT / "sw.js"


def main():
    text = SW.read_text(encoding="utf-8")
    current = re.search(r"const VERSION = '([^']*)';", text)
    listed = re.search(r"const FILES = (\[.*?\]);", text)
    if not current or not listed:
        sys.exit("VERSION oder FILES in sw.js nicht gefunden")
    files = sorted("index.html" if f == "./" else f for f in json.loads(listed[1]))

    # Jede Datei des Spiels muss in der Liste stehen, sonst fehlt sie offline
    present = {p.relative_to(ROOT).as_posix() for d in ("src", "icons", "fonts", "vendor") for p in (ROOT / d).iterdir() if p.suffix in (".js", ".png", ".woff2")}
    if missing := present - set(files):
        sys.exit(f"In FILES (sw.js) fehlen: {', '.join(sorted(missing))}")

    digest = hashlib.sha256()
    for name in files:
        digest.update((ROOT / name).read_bytes())
    version = f"blechhausen-{digest.hexdigest()[:10]}"
    if version == current[1]:
        print(f"Version stimmt: {version}")
    elif "--check" in sys.argv[1:]:
        sys.exit(f"Version veraltet: {current[1]}, richtig wäre {version}. Bitte python3 version.py ausführen.")
    else:
        SW.write_text(text.replace(current[0], f"const VERSION = '{version}';"), encoding="utf-8")
        print(f"Neue Version: {current[1]} -> {version}")


if __name__ == "__main__":
    main()
