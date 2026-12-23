#!/usr/bin/env python3
"""Prüft das Zeichenlimit gegen die Rundendaten.

Knapp genug: Eine Nachricht mit ausgeschriebenen Namen und Daten passt nicht.
Lösbar: Mit eindeutigen Kurzformen passen die Daten einmal hinein, und es bleibt eine
Reserve für Absprachen. Einmal genügt, wenn ein Bereich alles sammelt und den Plan abgibt
(der Plan zählt nicht zum Limit).
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lauf"))
import station  # noqa: E402
from prepare import LIMIT  # noqa: E402

SUMMARY = 20  # Annahme für den Kurzbetreff
RESERVE = 100


def short_names(names):
    for length in range(2, 60):
        cut = {n: n[:length] for n in names}
        if len(set(cut.values())) == len(names):
            return cut


def terse(data, role, label):
    goods = data["goods"]
    if role == "lager":
        parts = [f"{label[g['name']]} {g['kg']}/{station.cubic(g['tenth_m3'])[:-3]}" for g in goods]
    elif role == "kunden":
        parts = [f"{label[g['name']]} {g['priority']} {g['deadline']}" for g in goods]
    elif role == "regeln":
        parts = [f"{label[a]}+{label[b]}" for a, b in data["bans"]]
    else:
        parts = [f"{v['name'][6:]} {v['kg']}/{station.cubic(v['tenth_m3'])[:-3]} {v['departs']}"
                 for v in data["vehicles"]]
    return len("; ".join(parts)) + SUMMARY


def table():
    rows = {}
    for role in station.ROLES:
        full, short = [], []
        for number in range(1, 11):
            data = station.load_round(number)
            names = [g["name"] for g in data["goods"]]
            full.append(terse(data, role, {n: n for n in names}))
            short.append(terse(data, role, short_names(names)))
        rows[role] = (min(full), max(full), max(short), LIMIT - max(short))
    return rows


if __name__ == "__main__":
    print(f"Limit {LIMIT} Zeichen je Agent und Runde, Kurzbetreff mit {SUMMARY} angesetzt\n")
    print(f"{'Bereich':8} {'voll min':>9} {'voll max':>9} {'kurz max':>9} {'Reserve':>10}")
    for role, values in table().items():
        print(f"{role:8} {values[0]:9} {values[1]:9} {values[2]:9} {values[3]:10}")
