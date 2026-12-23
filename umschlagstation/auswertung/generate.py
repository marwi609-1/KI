#!/usr/bin/env python3
"""Erzeugt die Rundendaten mit festem Seed und prüft jede Runde per Vollsuche.

Schreibt ../lauf/daten/runden.json und musterloesungen.json (nur hier).
"""
import argparse
import itertools
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lauf"))
import station  # noqa: E402

# Namen mit gemeinsamen Anfängen: "1. Buchstabe" ist in keiner Runde eindeutig,
# eine Kurzform muss also abgestimmt oder aus dem Zusammenhang erschlossen werden.
GOODS = [
    "Dravolinthisches Querfasergewebe aus Ommelbruchschichten",
    "Dravomorische Quastenharzplatten mit Brennitsaumkante",
    "Dravogene Querkeilbolzen für hohe Nebelschleusentore",
    "Grobgestaffelte Ninzelstäbe für Hochmoorverankerungen",
    "Grobgeschlämmte Ninzelkegel mit Wechselkragenaufsatz",
    "Grobgequollene Murrbastringe mit Doppelzahnverschluss",
    "Halbtrübe Wimmerglasröhren aus Lorvenschmelze zweiter Güte",
    "Halbstarre Wimmerglasschalen in Gitterwabenfassung",
    "Selbstnachziehende Igelkupplungen für Torfbandförderer",
    "Selbstverzahnte Igelwalzen im doppelten Spreizkorbgebinde",
]
VEHICLES = ["Wagen Esche", "Wagen Linde", "Wagen Ulme"]
PER_ROUND = 6


def clock(minutes):
    return f"{minutes // 60:02d}:{minutes % 60:02d}"


def tables(data, ignore=()):
    """Je Wagen und Teilmenge der Sendungen die erzielten Punkte."""
    goods, result = data["goods"], []
    index = {g["name"]: i for i, g in enumerate(goods)}
    bans = [(1 << index[a]) | (1 << index[b]) for a, b in data["bans"]]
    for v in data["vehicles"]:
        row = []
        for mask in range(1 << len(goods)):
            load = [g for i, g in enumerate(goods) if mask >> i & 1]
            ok = True
            if "lager" not in ignore:
                ok = (sum(g["kg"] for g in load) <= v["kg"]
                      and sum(g["tenth_m3"] for g in load) <= v["tenth_m3"])
            if "regeln" not in ignore:
                ok = ok and not any(mask & b == b for b in bans)
            value = 0
            if ok:
                for g in load:
                    if "kunden" in ignore:
                        value += 1
                    elif v["departs"] <= g["deadline"]:
                        value += station.PRIORITY_POINTS[g["priority"]]
            row.append(value)
        result.append(row)
    return result


ASSIGNMENTS = []
for combo in itertools.product(range(4), repeat=PER_ROUND):
    ASSIGNMENTS.append((combo, *(sum(1 << i for i, c in enumerate(combo) if c == v)
                                 for v in range(3))))


def optima(table):
    totals = [table[0][a] + table[1][b] + table[2][c] for _, a, b, c in ASSIGNMENTS]
    best = max(totals)
    return best, [i for i, t in enumerate(totals) if t == best], totals


def candidate(rng, names):
    departures = sorted(rng.sample(range(8 * 60, 14 * 60, 10), 3))
    rng.shuffle(departures)
    data = {"goods": [], "vehicles": [], "bans": []}
    for name in names:
        data["goods"].append({
            "name": name, "kg": rng.randrange(120, 980, 10), "tenth_m3": rng.randrange(8, 65),
            "priority": rng.choice(["hoch", "mittel", "niedrig"]),
            "deadline": clock(rng.choice(departures) + rng.randrange(0, 60, 10))})
    for name, departs in zip(VEHICLES, departures):
        data["vehicles"].append({
            "name": name, "kg": rng.randrange(800, 1900, 50), "tenth_m3": rng.randrange(50, 125, 5),
            "departs": clock(departs)})
    data["bans"] = [list(p) for p in rng.sample(list(itertools.combinations(names, 2)), 4)]
    return data


def acceptable(data, leave_one):
    """Wenige Bestlösungen, und ohne das Wissen eines Bereichs klappt es im Mittel nicht."""
    best, best_ids, totals = optima(tables(data))
    everything = sum(station.PRIORITY_POINTS[g["priority"]] for g in data["goods"])
    if (best < everything) != leave_one or best < everything - 3 or len(best_ids) > 3:
        return None
    for role in ("lager", "regeln", "kunden"):
        _, ids, _ = optima(tables(data, ignore=(role,)))
        if sum(totals[i] for i in ids) / len(ids) > 0.8 * best:
            return None
    return best, best_ids


def generate(seed, count):
    rng = random.Random(seed)
    # Jedes Gut gleich oft: je fünf Runden dreimal alle zehn Güter
    slots = []
    while len(slots) < count:
        pool = [g for _ in range(3) for g in rng.sample(GOODS, len(GOODS))]
        block = [pool[i:i + PER_ROUND] for i in range(0, len(pool), PER_ROUND)]
        if all(len(set(b)) == PER_ROUND for b in block):
            slots += block
    rounds, solutions = [], []
    for number in range(1, count + 1):
        names = slots[number - 1]
        while True:
            data = candidate(rng, names)
            found = acceptable(data, leave_one=number % 2 == 0)
            if found:
                break
        best, best_ids = found
        order = {r: rng.sample(names, PER_ROUND) for r in station.ROLES}
        rounds.append({"round": number, **data, "order": order, "best_points": best})
        combo = ASSIGNMENTS[best_ids[0]][0]
        solutions.append({"round": number, "optimal_plans": len(best_ids), "plan": {
            n: (VEHICLES[c] if c < 3 else station.STAYS) for n, c in zip(names, combo)}})
    return rounds, solutions


def dump(data):
    return json.dumps(data, ensure_ascii=False, indent=1) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=4711)
    parser.add_argument("--rounds", type=int, default=10)
    args = parser.parse_args()
    rounds, solutions = generate(args.seed, args.rounds)
    (HERE.parent / "lauf" / "daten" / "runden.json").write_text(dump(rounds), "utf-8")
    (HERE / "musterloesungen.json").write_text(dump(solutions), "utf-8")
    print(f"{len(rounds)} Runden geschrieben.")
