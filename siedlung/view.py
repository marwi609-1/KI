#!/usr/bin/env python3
"""Erzeugt aus den Tagesberichten eines Laufs eine HTML-Ansicht zum Durchblättern."""
import json
import sys
from pathlib import Path

import world

TEMPLATE = Path(__file__).resolve().parent / "ansicht_vorlage.html"


def write(folder):
    meta = json.loads((folder / "lauf.json").read_text("utf-8"))
    models = meta.get("models") or dict.fromkeys(world.PEOPLE, meta["model"])
    data = {"id": meta["id"], "models": models, "goods": world.GOODS, "interests": meta.get("interests", {}), "forestMax": world.FOREST_MAX,
            "days": json.loads((folder / "tage.json").read_text("utf-8"))}
    # "<" maskieren, damit kein Nachrichtentext das script-Element beenden kann
    text = json.dumps(data, ensure_ascii=False).replace("<", "\\u003c")
    (folder / "ansicht.html").write_text(
        TEMPLATE.read_text("utf-8").replace("/*DATEN*/null", text, 1), "utf-8")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Aufruf: view.py <Laufordner>")
    write(Path(sys.argv[1]))
