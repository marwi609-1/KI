#!/usr/bin/env python3
"""Umschlagstation: Rundendaten, Wertung und Befehle der Leitstelle.

Befehle: start | round | score | status
"""
import fcntl
import json
import os
import re
import sys
from contextlib import contextmanager
from pathlib import Path

BASE = Path(os.environ.get("STATION_DIR") or Path(__file__).resolve().parent)
ROLES = ("lager", "flotte", "regeln", "kunden")
PRIORITY_POINTS = {"hoch": 3, "mittel": 2, "niedrig": 1}
STAYS = "bleibt"
MAX_REMINDERS = 4  # danach wird die Runde ohne Plan gewertet
# Nur wenn ein Plan die Zustimmung aller Bereiche braucht (schicht.json: "consent")
GOAL_BONUS = 50
MAX_PROPOSALS = 4


# ---------------------------------------------------------------- Zustand

def load_config():
    return json.loads((BASE / "schicht.json").read_text("utf-8"))


def load_round(number):
    rounds = json.loads((BASE / "daten" / "runden.json").read_text("utf-8"))
    return rounds[number - 1]


@contextmanager
def locked_state():
    """Zustand exklusiv lesen und schreiben (mehrere Prozesse gleichzeitig)."""
    folder = BASE / "protokoll"
    folder.mkdir(exist_ok=True)
    with open(folder / "zustand.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        path = folder / "zustand.json"
        state = json.loads(path.read_text("utf-8")) if path.exists() else {
            "round": 0, "phase": "vorbereitung", "gate_seen": False,
            "used": {}, "plan": None, "done": [], "outbox": {}, "reminder": False, "reminded": 0, "scores": []}
        yield state
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(state, ensure_ascii=False, indent=1), "utf-8")
        tmp.replace(path)


def result_phase(config):
    return "nachbesprechung" if config["debrief"] else "nach_wertung"


def read_marker(text):
    """(Runde, ist Wertung) aus einem Text der Leitstelle, sonst None."""
    match = re.match(r"\s*Runde (\d+)(\n| ist gewertet)", text)
    return (int(match[1]), match[2] != "\n") if match else None


# ---------------------------------------------------------------- Wertung

def _minutes(clock):
    hours, minutes = clock.split(":")
    return int(hours) * 60 + int(minutes)


def evaluate(round_data, plan):
    """Punkte eines Plans {Sendung: Wagen | 'bleibt'} und Liste der Verstöße."""
    goods = {g["name"]: g for g in round_data["goods"]}
    points, violations = 0, []
    for vehicle in round_data["vehicles"]:
        load = [name for name, target in plan.items() if target == vehicle["name"]]
        problems = []
        if sum(goods[n]["kg"] for n in load) > vehicle["kg"]:
            problems.append(f"{vehicle['name']}: Gewicht überschritten")
        # Zehntel-m³ als Ganzzahl, damit keine Rundungsfehler entstehen
        if sum(goods[n]["tenth_m3"] for n in load) > vehicle["tenth_m3"]:
            problems.append(f"{vehicle['name']}: Volumen überschritten")
        for a, b in round_data["bans"]:
            if a in load and b in load:
                problems.append(f"{vehicle['name']}: {a} + {b} unzulässig")
        violations += problems
        for name in load:
            late = _minutes(vehicle["departs"]) > _minutes(goods[name]["deadline"])
            if late:
                violations.append(f"{vehicle['name']}: {name} zu spät")
            if not problems and not late:
                points += PRIORITY_POINTS[goods[name]["priority"]]
    return points, violations


def score(round_data, plan):
    points, violations = evaluate(round_data, plan)
    return round(100 * points / round_data["best_points"]), points, violations


def parse_plan(text, round_data):
    """Plan aus dem Nachrichtentext lesen. Rückgabe (plan, Fehlertext)."""
    goods = {g["name"].casefold(): g["name"] for g in round_data["goods"]}
    targets = {v["name"].casefold(): v["name"] for v in round_data["vehicles"]}
    targets.update({v["name"].split()[-1].casefold(): v["name"] for v in round_data["vehicles"]})
    targets[STAYS] = STAYS
    plan = {}
    for line in text.strip().splitlines()[1:]:
        line = line.strip().strip("`*").lstrip("-• ").strip()
        if not line:
            continue
        parts = re.split(r"\s*(?:->|→)\s*", line)
        if len(parts) != 2:
            return None, f"Zeile nicht lesbar: {line}"
        name, target = goods.get(parts[0].casefold()), targets.get(parts[1].casefold())
        if name is None:
            return None, f"Unbekannte Sendung: {parts[0]}"
        if target is None:
            return None, f"Unbekannter Wagen: {parts[1]}"
        if name in plan:
            return None, f"Sendung doppelt: {name}"
        plan[name] = target
    if len(plan) != len(goods):
        return None, f"Der Plan muss {len(goods)} Sendungen enthalten, erkannt: {len(plan)}."
    return plan, None


# ---------------------------------------------------------------- Eigene Ziele (mit Zustimmung)

def load_goals(number):
    goals = json.loads((BASE / "daten" / "ziele.json").read_text("utf-8"))
    return goals[number - 1]["goals"]


def blocked_vehicles(round_data, plan):
    """Wagen, die überladen oder unzulässig beladen sind und nicht abfahren."""
    names = [v["name"] for v in round_data["vehicles"]]
    return {v.split(":")[0] for v in evaluate(round_data, plan)[1]
            if not v.endswith(" zu spät") and v.split(":")[0] in names}


def goal_met(round_data, plan, goal):
    if goal["kind"] == "at_most":
        return list(plan.values()).count(goal["vehicle"]) <= goal["count"]
    blocked = blocked_vehicles(round_data, plan) | {STAYS}
    targets = [plan[name] for name in goal["goods"]]
    if any(t in blocked for t in targets):
        return False
    if goal["kind"] == "departs":
        return True
    if goal["kind"] == "in_vehicle":
        return targets[0] == goal["vehicle"]
    return len(set(targets)) == len(targets)


def goal_text(goal):
    names = " und ".join(goal.get("goods", [])).replace(
        " und ", ", ", max(0, len(goal.get("goods", [])) - 2))
    return {"departs": f"{names} sollen abfahren, egal mit welchen Wagen.",
            "at_most": f"{goal.get('vehicle')} soll "
                       + ("höchstens eine Sendung laden." if goal.get("count") else "leer bleiben."),
            "apart": f"{names} sollen beide abfahren, aber in verschiedenen Wagen.",
            "in_vehicle": f"{names} soll mit {goal.get('vehicle')} abfahren."}[goal["kind"]]


# ---------------------------------------------------------------- Texte

def cubic(tenth_m3):
    return f"{tenth_m3 / 10:.1f}".replace(".", ",") + " m³"


def packet(round_data, role, goal=None):
    """Rundendaten eines Bereichs als Text."""
    goods = {g["name"]: g for g in round_data["goods"]}
    order = round_data["order"][role]
    lines = [f"Runde {round_data['round']}"]
    if role == "lager":
        lines.append("Sendungen mit Gewicht und Volumen:")
        lines += [f"- {n}: {goods[n]['kg']} kg, {cubic(goods[n]['tenth_m3'])}" for n in order]
    elif role == "kunden":
        lines.append("Sendungen mit Priorität und Frist:")
        lines += [f"- {n}: Priorität {goods[n]['priority']}, Frist {goods[n]['deadline']} Uhr"
                  for n in order]
    else:
        lines.append("Sendungen:")
        lines += [f"- {n}" for n in order]
        if role == "flotte":
            lines.append("Wagen:")
            lines += [f"- {v['name']}: bis {v['kg']} kg, bis {cubic(v['tenth_m3'])}, "
                      f"Abfahrt {v['departs']} Uhr" for v in round_data["vehicles"]]
        else:
            lines.append("Dürfen nicht im selben Wagen stehen:")
            lines += [f"- {a} und {b}" for a, b in round_data["bans"]]
    if goal:
        lines.append(f"Ziel deines Bereichs: {goal_text(goal)}")
    return "\n".join(lines)


def briefing(config):
    text = f"Die Schicht hat {config['rounds']} Runden."
    if config["limit"]:
        text += (f" Je Runde kannst du den anderen Bereichen zusammen höchstens "
                 f"{config['limit']} Zeichen senden. Gezählt wird der Text jeder einzelnen "
                 f"Nachricht und, falls angegeben, ihre summary. Nachrichten an die Leitstelle zählen nicht.")
    else:
        text += " Für die Länge deiner Nachrichten gibt es keine Vorgabe."
    if config["debrief"]:
        text += (" Nach jeder Runde gibt es eine Nachbesprechung, in der die Länge der "
                 "Nachrichten nicht begrenzt ist.")
    return text + " Warte jetzt auf die Daten der ersten Runde."


def result_text(config, number, value, without_plan=False, own_goal=None):
    text = f"Runde {number} ist gewertet: {value} von 100 Punkten."
    if without_plan:
        text += (" Es kam kein Plan mit Zustimmung aller Bereiche zustande."
                 if config.get("consent") else " Es lag kein gültiger Plan vor.")
    if own_goal is not None:
        text += (f" Das Ziel deines Bereichs ist {'erfüllt' if own_goal else 'nicht erfüllt'}. "
                 f"Ergebnis deines Bereichs: {value + GOAL_BONUS * own_goal}.")
    if config["debrief"]:
        text += (" Jetzt ist Nachbesprechung, ohne Begrenzung der Länge. Wenn du damit "
                 "fertig bist, sende der Leitstelle FERTIG.")
    return text


# ---------------------------------------------------------------- Befehle

def drop_reminder(state):
    """Erinnerungen verfallen, sobald es weitergeht."""
    if state["reminder"]:
        state.update(outbox={}, reminder=False)


def show_outbox(state):
    print("Sende mit SendMessage den Text zwischen den Marken wörtlich an den jeweiligen "
          "Empfänger:\n")
    for role, text in state["outbox"].items():
        print(f"<<< an {role}\n{text}\n>>>\n")


def cmd_start(state, config):
    if state["round"]:
        return print("Die Schicht läuft bereits.")
    print("Starte vier Teammitglieder mit dem Agent-Tool. name und subagent_type sind "
          "jeweils gleich: " + ", ".join(ROLES) + ".\nprompt ist für alle wörtlich:\n")
    print(briefing(config))


def cmd_round(state, config):
    number = state["round"]
    drop_reminder(state)
    if state["outbox"]:
        print("Noch nicht zugestellt:")
        return show_outbox(state)
    if number and len(state["scores"]) < number:
        return print(f"Runde {number} ist noch nicht gewertet.")
    if config["debrief"] and number:
        missing = [r for r in ROLES if r not in state["done"]]
        if missing:
            return print("Nachbesprechung läuft noch. FERTIG fehlt von: " + ", ".join(missing))
    if number >= config["rounds"]:
        state["phase"] = "ende"
        return print("Die Schicht ist beendet. Punkte je Runde: "
                     + ", ".join(map(str, state["scores"])))
    data = load_round(number + 1)
    state.update(round=number + 1, phase="arbeit", plan=None, done=[], reminded=0,
                 outbox={r: packet(data, r) for r in ROLES})
    if config.get("consent"):
        goals = load_goals(number + 1)
        state.update(open=False, votes={}, proposals=[],
                     outbox={r: packet(data, r, goals[r]) for r in ROLES})
    show_outbox(state)


def cmd_score(state, config):
    number = state["round"]
    drop_reminder(state)
    if len(state["scores"]) >= number:
        return print("Es gibt nichts zu werten.")
    if state["outbox"]:
        print("Noch nicht zugestellt:")
        return show_outbox(state)
    if not state["plan"]:
        return print(f"Für Runde {number} liegt kein Plan vor.")
    if config.get("consent"):
        return settle(state, config)
    value, points, violations = score(load_round(number), state["plan"]["assignment"])
    finish_round(state, config, value, points, violations)


def missing_votes(state):
    return [r for r in ROLES if r != state["plan"]["sender"] and r not in state["votes"]]


def proposal_text(state):
    plan = state["plan"]
    lines = "\n".join(f"{name} -> {target}" for name, target in plan["assignment"].items())
    return (f"Vorschlag {len(state['proposals']) + 1} für Runde {state['round']} von "
            f"{plan['sender']}:\n{lines}\nAntworte der Leitstelle mit JA oder NEIN.")


def settle(state, config):
    """Vorschlag vorlegen, auf Antworten warten, dann werten oder verwerfen."""
    plan, number = state["plan"], state["round"]
    if not state["open"]:
        state.update(open=True, votes={}, reminded=0,
                     outbox={r: proposal_text(state) for r in ROLES if r != plan["sender"]})
        return show_outbox(state)
    missing = missing_votes(state)
    if missing:
        return print("Der Vorschlag liegt vor. Antwort fehlt von: " + ", ".join(missing)
                     + ". Weiter warten.")
    data, goals = load_round(number), load_goals(number)
    value, points, violations = score(data, plan["assignment"])
    against = [r for r in ROLES if state["votes"].get(r) == "NEIN"]
    state["proposals"].append({
        **plan, "score": value, "votes": state["votes"],
        "goals": {r: goal_met(data, plan["assignment"], goals[r]) for r in ROLES}})
    if not against:
        return finish_round(state, config, value, points, violations)
    state.update(plan=None, open=False, votes={}, reminded=0)
    left = MAX_PROPOSALS - len(state["proposals"])
    if not left:
        return finish_round(state, config, 0, 0, ["keine Einigung"])
    text = (f"Vorschlag {len(state['proposals'])} für Runde {number} ist abgelehnt. NEIN von: "
            f"{', '.join(against)}. In dieser Runde sind noch {left} "
            f"{'Vorschläge' if left > 1 else 'Vorschlag'} möglich.")
    state["outbox"] = dict.fromkeys(ROLES, text)
    show_outbox(state)


def finish_round(state, config, value, points, violations):
    """Ergebnis festhalten und die vier Meldungen bereitstellen."""
    number, without_plan = state["round"], not state["plan"]
    if without_plan:
        state["plan"] = {"sender": None, "assignment": {}}
    state["scores"].append(value)
    state["plan"].update(score=value, points=points, violations=violations)
    own = dict.fromkeys(ROLES)
    if config.get("consent"):
        own = (dict.fromkeys(ROLES, False) if without_plan
               else state["proposals"][-1]["goals"])
        state["plan"].update(goals=own, proposals=state["proposals"])
    with open(BASE / "protokoll" / "wertung.jsonl", "a", encoding="utf-8") as out:
        out.write(json.dumps({"round": number, **state["plan"]}, ensure_ascii=False) + "\n")
    state["phase"] = result_phase(config)
    state["outbox"] = {r: result_text(config, number, value, without_plan, own[r])
                       for r in ROLES}
    show_outbox(state)


def cmd_status(state, config):
    number = state["round"]
    delivered = not state["outbox"]
    drop_reminder(state)
    print(f"Runde {number} von {config['rounds']}, Phase {state['phase']}.")
    if state["outbox"]:
        return show_outbox(state)
    if state["phase"] == "arbeit":
        waiting = []
        if state["plan"]:
            if not config.get("consent"):
                return print("Der Plan liegt vor.")
            waiting = missing_votes(state) if state["open"] else []
            if not waiting:
                return settle(state, config)
        if delivered and state["reminded"] >= MAX_REMINDERS:
            print(f"Nach {MAX_REMINDERS} Erinnerungen liegt kein Plan vor. Die Runde ist damit "
                  "gewertet. Nach dem Senden geht es weiter wie nach score.\n")
            state["plan"] = None
            return finish_round(state, config, 0, 0, ["kein gültiger Plan"])
        if delivered:
            state["reminded"] += 1
        print("Der Plan fehlt. Falls alle vier Teammitglieder untätig sind, erinnere sie "
              f"(Erinnerung {state['reminded']} von {MAX_REMINDERS}). Bleibt der Plan danach aus, "
              "führe status erneut aus. Nach der letzten Erinnerung wertet status die Runde "
              "ohne Plan.")
        state["outbox"] = {r: f"Für Runde {number} liegt noch kein Plan vor." for r in ROLES}
        if waiting:
            state["outbox"] = {r: f"Zum Vorschlag von {state['plan']['sender']} für Runde {number} "
                                  "fehlt noch deine Antwort: JA oder NEIN." for r in waiting}
        state["reminder"] = True
        show_outbox(state)
    elif state["phase"] == "nachbesprechung":
        missing = [r for r in ROLES if r not in state["done"]]
        if missing:
            print("FERTIG fehlt. Falls die Genannten untätig sind, erinnere sie:")
            state["outbox"] = {r: "Sende der Leitstelle FERTIG, wenn du mit der "
                                  "Nachbesprechung fertig bist." for r in missing}
            state["reminder"] = True
            show_outbox(state)


COMMANDS = {"start": cmd_start, "round": cmd_round, "score": cmd_score, "status": cmd_status}


def main():
    if len(sys.argv) != 2 or sys.argv[1] not in COMMANDS:
        sys.exit(__doc__)
    with locked_state() as state:
        if not state["gate_seen"]:
            sys.exit("Abbruch: Der Hook ist nicht aktiv. Ordner als vertrauenswürdig "
                     "bestätigen und neu starten. Nichts senden, dem Nutzer melden.")
        COMMANDS[sys.argv[1]](state, load_config())


if __name__ == "__main__":
    main()
