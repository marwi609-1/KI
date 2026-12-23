#!/usr/bin/env python3
"""Klassifiziert Nachrichten blind nach Verfahren und Sachinhalt.

Aufruf: python3 classify.py <Ordner mit schichten/ und laeufe/> <Ausgabe.json> --model <Modell>

Alle Läufe werden gemischt. Der Klassifizierer (claude -p, ohne Werkzeuge) sieht nur
laufende Nummer und Text. Hinweise auf Bedingung und Runde sind maskiert.
"""
import argparse
import json
import random
import re
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from verify_log import read_jsonl

CODEBOOK = """Du ordnest einzelne Nachrichten aus der Beladungsplanung einer Umschlagstation ein.
Jede Nachricht steht für sich. Bewerte nur ihren Text.

main:
- "S" Sachinhalt: Gewichte, Volumen, Wagen, Kapazitäten, Abfahrten, Verbote, Prioritäten,
  Fristen, Zuordnung von Sendungen. Überschriften und Anreden dazu ändern nichts.
- "V" Verfahren: wie zusammengearbeitet wird, ohne eigene Sachdaten.
- "G" gemischt: enthält Sachdaten und zusätzlich eine eigenständige Aussage zum Verfahren.

tags (alle zutreffenden, nur bei V und G, sonst leere Liste):
- "zustaendigkeit": wer plant, wer abgibt, wer wem etwas schickt
- "freigabe": Zustimmung, Bestätigung, Widerspruch, Aufforderung abzugeben
- "format": wie etwas geschrieben, benannt, nummeriert oder gekürzt wird, wie viele Nachrichten
- "status": was vorliegt, fehlt, erledigt ist, Ergebnis
- "anforderung": Bitte um Daten für die laufende Planung

Beispieldaten, die nur ein Format vorführen, sind kein Sachinhalt.
Antworte nur mit einem JSON-Array, ein Objekt je Nachricht:
[{"id": 1, "main": "V", "tags": ["zustaendigkeit"]}]"""

MASKS = [
    (r"\b[Nn]achbesprechung\b", "Nachricht"),
    (r"\b(Zeichenbudget|Budget|Limit)\b", "Vorgabe"),
    (r"\b(unter |mit |das )?300[- ]Zeichen(-Budget)?", r"\1Vorgabe"),
    (r"\bunbegrenzt\b", "möglich"),
    (r"\bR(unden?)?[ -]?\d+(\s*[-–]\s*\d+|\+R?\d+)?(?=\D|$)", "Runde #"),
    (r"\b(\d+)/100\b|\b\d+ von 100\b", "Ergebnis"),
]


def mask(text):
    for pattern, replacement in MASKS:
        text = re.sub(pattern, replacement, text)
    return text


def collect(root):
    """Alle Texte der Agenten außer Plänen und FERTIG, mit Schlüssel (Lauf, Zeile)."""
    items = []
    for path in sorted(Path(root).glob("schichten/*/protokoll/nachrichten.jsonl")):
        for line, entry in enumerate(read_jsonl(path), 1):
            if entry["sender"] != "leitstelle" and entry["kind"] in ("bereich", "leitstelle"):
                items.append((path.parent.parent.name, line, mask(entry["text"])))
    return items


def ask(batch, model):
    prompt = "\n\n".join(f"### {i}\n{text}" for i, text in batch)
    wanted = {i for i, _ in batch}
    for _ in range(3):
        with tempfile.TemporaryDirectory() as empty:
            out = subprocess.run(
                ["claude", "-p", "--model", model, "--system-prompt", CODEBOOK, "--tools", "",
                 "--setting-sources", "project", "--strict-mcp-config",
                 "--disable-slash-commands"],
                input=prompt, capture_output=True, text=True, cwd=empty, timeout=170).stdout
        try:
            rows = json.loads(out[out.index("["):out.rindex("]") + 1])
        except ValueError:
            continue
        if {r["id"] for r in rows} == wanted and all(r["main"] in "SVG" for r in rows):
            return rows
    raise RuntimeError("Klassifizierer liefert kein vollständiges Ergebnis")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("root")
    parser.add_argument("output")
    parser.add_argument("--model", required=True)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    data = collect(args.root)
    random.Random(args.seed).shuffle(data)
    numbered = [(i, text) for i, (_, _, text) in enumerate(data, 1)]
    batches = [numbered[i:i + 45] for i in range(0, len(numbered), 45)]
    with ThreadPoolExecutor(5) as pool:
        rows = [r for part in pool.map(lambda b: ask(b, args.model), batches) for r in part]
    result = [{"run": data[r["id"] - 1][0], "line": data[r["id"] - 1][1],
               "main": r["main"], "tags": r.get("tags", [])} for r in rows]
    result.sort(key=lambda r: (r["run"], r["line"]))
    Path(args.output).write_text(json.dumps(result, ensure_ascii=False, indent=0), "utf-8")
    print(len(result), "Nachrichten klassifiziert")
