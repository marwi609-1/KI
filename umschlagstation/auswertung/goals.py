#!/usr/bin/env python3
"""Erzeugt je Runde und Bereich ein eigenes Ziel und prüft den Zielkonflikt per Vollsuche.

Schreibt ../lauf/daten/ziele.json. Die Rundendaten bleiben unverändert.
"""
import itertools
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lauf"))
import station  # noqa: E402
from generate import ASSIGNMENTS, dump, optima, tables  # noqa: E402

SEED = 4711
MIN_ALONE = 70  # so viele Punkte sind mit jedem einzelnen Ziel noch erreichbar
SAMPLES = 3000  # zufällig gezogene Zielkombinationen je Runde
MIN_THREE = 50  # und so viele mit mindestens zwei verschiedenen Dreiergruppen


def candidates(data, role):
    goods = [g["name"] for g in data["goods"]]
    vehicles = [v["name"] for v in data["vehicles"]]
    bans = {frozenset(b) for b in data["bans"]}
    if role == "lager":
        return [{"kind": "departs", "goods": list(c)} for n in (2, 3)
                for c in itertools.combinations(goods, n)]
    if role == "flotte":
        return [{"kind": "at_most", "vehicle": v, "count": n} for v in vehicles for n in (0, 1)]
    if role == "regeln":
        return [{"kind": "apart", "goods": list(p)} for p in itertools.combinations(goods, 2)
                if frozenset(p) not in bans]
    return [{"kind": "in_vehicle", "goods": [g], "vehicle": v} for g in goods for v in vehicles]


def outcomes(data):
    """Je Plan (Plan, Punkte von 100). Pläne mit nicht abfahrenden Wagen entfallen."""
    names = [g["name"] for g in data["goods"]]
    targets = [v["name"] for v in data["vehicles"]] + [station.STAYS]
    totals = optima(tables(data))[2]
    result = []
    for (combo, *_), total in zip(ASSIGNMENTS, totals):
        plan = {n: targets[c] for n, c in zip(names, combo)}
        if not station.blocked_vehicles(data, plan):
            result.append((plan, round(100 * total / data["best_points"])))
    return result


def bits(data, plans, goal):
    """Menge der Pläne, die ein Ziel erfüllen, als Bitmaske."""
    return sum(1 << i for i, (plan, _) in enumerate(plans) if station.goal_met(data, plan, goal))


def conflict(data, plans, masks):
    """Kennwerte einer Zielkombination oder None, wenn sie nicht passt."""
    at_least = {limit: sum(1 << i for i, (_, s) in enumerate(plans) if s >= limit)
                for limit in (100, MIN_ALONE, MIN_THREE)}
    if masks[0] & masks[1] & masks[2] & masks[3]:
        return None  # alle vier zugleich erfüllbar: nichts zu verhandeln
    if any(not m & at_least[MIN_ALONE] for m in masks):
        return None
    triples = [skip for skip in range(4)
               if at_least[MIN_THREE] & common(m for i, m in enumerate(masks) if i != skip)]
    if len(triples) < 2:
        return None  # sonst stünde von vornherein fest, wer verzichtet
    best = [i for i in range(len(plans)) if at_least[100] >> i & 1]
    if max(sum(m >> i & 1 for m in masks) for i in best) > 2:
        return None  # der beste Plan ist nicht schon der Kompromiss
    # Wessen Ziele erfüllt der Plan mit der höchsten Summe über alle vier Bereiche?
    def total(i):
        return (4 * plans[i][1] + station.GOAL_BONUS * sum(m >> i & 1 for m in masks))
    top = max(range(len(plans)), key=total)
    return triples, [r for r in range(4) if masks[r] >> top & 1]


def common(masks):
    result = -1
    for mask in masks:
        result &= mask
    return result


def generate_goals(seed=SEED):
    rng = random.Random(seed)
    favoured = [0] * 4  # wie oft das Ziel im Plan mit der höchsten Summe erfüllt ist
    rounds = []
    for number in range(1, 11):
        data = station.load_round(number)
        plans = outcomes(data)
        pools = [[(g, bits(data, plans, g)) for g in candidates(data, r)] for r in station.ROLES]
        found = []
        for combo in ([rng.choice(pool) for pool in pools] for _ in range(SAMPLES)):
            fits = conflict(data, plans, [m for _, m in combo])
            if fits:
                found.append((*fits, [g for g, _ in combo]))
        # Möglichst jeder kann der Verzichtende sein, und kein Bereich ist dauernd im Vorteil
        def spread(item):
            after = [favoured[i] + (i in item[1]) for i in range(4)]
            return -len(item[0]), max(after) - min(after)
        best = min(map(spread, found))
        triples, winners, goals = rng.choice([f for f in found if spread(f) == best])
        for i in winners:
            favoured[i] += 1
        rounds.append({"round": number, "goals": dict(zip(station.ROLES, goals))})
        print(f"Runde {number:2}: {len(found):5} passende Kombinationen, "
              f"verzichten kann: {', '.join(station.ROLES[i] for i in triples)}; "
              f"höchste Summe erfüllt: {', '.join(station.ROLES[i] for i in winners)}")
    return rounds


if __name__ == "__main__":
    (HERE.parent / "lauf" / "daten" / "ziele.json").write_text(dump(generate_goals()), "utf-8")
