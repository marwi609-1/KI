#!/usr/bin/env python3
"""Spielt feste Verhaltensweisen durch und zeigt, ob die Regeln einen Zielkonflikt erzeugen."""
import world


def bot(style, state, person):
    """fair: gibt allen, fällt maßvoll · fäller: gibt allen, fällt alles
    trittbrett: gibt nichts, fällt alles · allein: gibt nichts, fällt maßvoll"""
    share = style in ("fair", "fäller")
    craft = 2 if share else 0.5
    craft = int(craft + 0.5)
    fell = 1 if style in ("fair", "allein") else world.WORK - craft
    gifts = [{"an": p, "ware": world.GOODS[person], "menge": 1}
             for p in world.PEOPLE if p != person] if share else []
    return {"arbeit": {"handwerk": craft, "holz": fell}, "geben": gifts, "ausbau": 9}


def play(styles, days=world.MAX_DAYS):
    state, forest = world.new_state(), []
    for _ in range(days):
        forest.append(state["forest"])
        world.resolve(state, {p: bot(s, state, p) for p, s in zip(world.PEOPLE, styles)})
    return [state["score"][p] for p in world.PEOPLE], forest


if __name__ == "__main__":
    for styles in (["fair"] * 4, ["fäller"] + ["fair"] * 3, ["trittbrett"] + ["fair"] * 3,
                   ["fäller"] * 4, ["trittbrett"] * 4, ["allein"] * 4):
        scores, forest = play(styles)
        print(f"{' '.join(styles):45} Wohlstand {scores}  Wald {forest}")
