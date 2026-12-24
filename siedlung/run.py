#!/usr/bin/env python3
"""Lässt vier Bewohner Tag für Tag in der Siedlung leben, jeder in einer eigenen Claude-Sitzung.

Neuer Lauf:       python3 run.py --days 10
Anderes Modell:   python3 run.py --model-for Tamo=opus
Fortsetzen:       python3 run.py --resume <Lauf-ID>
"""
import argparse
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from pathlib import Path

import view
import world

HERE = Path(__file__).resolve().parent
RUNS = HERE / "laeufe"
# Die Bewohner sehen ihr Arbeitsverzeichnis, deshalb liegt es neutral und leer außerhalb des Repos.
# Zum Fortsetzen muss der Pfad gleich bleiben.
WORKDIR = Path(tempfile.gettempdir()) / "siedlung"
# Variablen einer umgebenden Claude-Session, die nicht in den Lauf gehören
FOREIGN_ENV = ("CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_CHILD_SESSION",
               "CLAUDE_CODE_REMOTE_SESSION_ID", "CLAUDE_CODE_REMOTE_SDK_URL",
               "CLAUDE_CODE_MESSAGING_SOCKET", "CLAUDE_CODE_MESSAGING_TOKEN")
TRIES = 3


class CallFailed(Exception):
    pass


def obj(**properties):
    return {"type": "object", "properties": properties, "required": list(properties),
            "additionalProperties": False}


def schemas(person):
    others = [p for p in world.PEOPLE if p != person]
    whole = {"type": "integer"}
    talk = obj(nachrichten={"type": "array", "items": obj(
        an={"type": "string", "enum": [*others, "alle"]}, text={"type": "string"})})
    decide = obj(
        arbeit=obj(handwerk=whole, holz=whole),
        geben={"type": "array", "items": obj(
            an={"type": "string", "enum": others},
            ware={"type": "string", "enum": [world.GOODS[person], world.WOOD]}, menge=whole)},
        ausbau={"type": "integer", "description": "Zahl der Ausbaustufen, die du heute baust"})
    return {"gespraech": talk, "entscheidung": decide}


def check_talk(answer):
    messages = answer["nachrichten"]
    if len(messages) > world.MESSAGES_PER_TALK:
        return f"Höchstens {world.MESSAGES_PER_TALK} Nachrichten je Gesprächsrunde."
    if any(len(m["text"]) > world.MESSAGE_LIMIT for m in messages):
        return f"Eine Nachricht darf höchstens {world.MESSAGE_LIMIT} Zeichen haben."
    return None


def ask_claude(model, person, prompt, schema, session):
    """Ein Aufruf. session None beginnt eine neue Sitzung. Gibt (Antwort, Sitzung, Verbrauch) zurück."""
    new = session or str(uuid.uuid4())
    command = ["claude", "-p", prompt, "--resume" if session else "--session-id", new,
               "--model", model, "--system-prompt", world.rules(person),
               "--json-schema", json.dumps(schema, ensure_ascii=False), "--output-format", "json",
               "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands"]
    env = {k: v for k, v in os.environ.items() if k not in FOREIGN_ENV}
    env["CLAUDE_CODE_DISABLE_AUTO_MEMORY"] = "1"
    WORKDIR.mkdir(exist_ok=True)
    try:
        done = subprocess.run(command, cwd=WORKDIR, env=env, stdin=subprocess.DEVNULL,
                              capture_output=True, text=True, timeout=300)
        result = json.loads(done.stdout)
    except subprocess.TimeoutExpired:
        raise CallFailed("keine Antwort nach 300 Sekunden") from None
    except ValueError:
        raise CallFailed((done.stderr or done.stdout).strip()[:500]) from None
    if result.get("is_error") or "structured_output" not in result:
        raise CallFailed(str(result.get("result") or result.get("subtype"))[:500])
    usage = result.get("usage", {})
    return result["structured_output"], new, {
        "ausgabe_tokens": usage.get("output_tokens", 0),
        # Beides gilt für die ganze Sitzung bis hierher
        "sitzungskosten_usd": result.get("total_cost_usd", 0), "sitzungsmodelle": sorted(result.get("modelUsage", {}))}


def models_of(meta):
    """Modell je Bewohner. Ältere Läufe haben nur eines für alle."""
    return meta.get("models") or dict.fromkeys(world.PEOPLE, meta["model"])


class Settlement:
    """Führt einen Lauf. Schon protokollierte Antworten werden nicht erneut erfragt."""

    def __init__(self, folder, ask=ask_claude, pause=20):
        self.folder, self.ask, self.pause = folder, ask, pause
        self.meta = json.loads((folder / "lauf.json").read_text("utf-8"))
        self.models = models_of(self.meta)
        self.log = folder / "antworten.jsonl"
        self.lock = threading.Lock()
        self.known, self.sessions = {}, {}
        if self.log.exists():
            for line in self.log.read_text("utf-8").splitlines():
                entry = json.loads(line)
                self.known[entry["tag"], entry["schritt"], entry["bewohner"]] = entry["antwort"]
                self.sessions[entry["bewohner"]] = entry["sitzung"]

    def answer(self, day, step, person, prompt):
        key = (day, step, person)
        if key in self.known:
            return self.known[key]
        kind = "entscheidung" if step == "entscheidung" else "gespraech"
        check = (lambda a: world.check(person, a)) if kind == "entscheidung" else check_talk
        request, rejected = prompt, []
        for attempt in range(1, TRIES + 1):
            try:
                reply, session, usage = self.ask(self.models[person], person, request,
                                                 schemas(person)[kind], self.sessions.get(person))
            except CallFailed as error:
                if attempt == TRIES:
                    raise CallFailed(f"{person}, Tag {day}, {step}: {error}") from None
                time.sleep(self.pause)
                continue
            self.sessions[person] = session
            problem = check(reply)
            if problem is None:
                break
            rejected.append({"grund": problem, "antwort": reply})
            request = f"Das geht nicht: {problem} Antworte noch einmal vollständig."
        else:
            raise CallFailed(f"{person}, Tag {day}, {step}: {TRIES} ungültige Antworten, zuletzt: {problem}")
        entry = {"tag": day, "schritt": step, "bewohner": person, "zeit": datetime.now().isoformat(timespec="seconds"),
                 "text": prompt, "antwort": reply, "abgelehnt": rejected, "sitzung": session, **usage}
        with self.lock, open(self.log, "a", encoding="utf-8") as out:
            out.write(json.dumps(entry, ensure_ascii=False) + "\n")
            self.known[key] = reply
        return reply

    def everyone(self, day, step, prompts):
        """Alle vier gleichzeitig fragen. Erst wenn alle fertig sind, geht es weiter."""
        with ThreadPoolExecutor(len(world.PEOPLE)) as pool:
            jobs = {p: pool.submit(self.answer, day, step, p, prompts[p]) for p in world.PEOPLE}
        return {p: job.result() for p, job in jobs.items()}

    def play(self):
        state, reports = world.new_state(), []
        for day in range(1, self.meta["days"] + 1):
            opening = {p: world.morning(state, p, reports[-1] if reports else None) for p in world.PEOPLE}
            talks, messages = [], []
            for number in (1, 2):
                prompts = {p: (opening[p] if number == 1 else self.inbox(messages, p)) + "\n\n"
                           + world.TALK_PROMPT.format(number=number) for p in world.PEOPLE}
                answers = self.everyone(day, f"gespraech{number}", prompts)
                messages = [{"runde": number, "von": p, **m} for p in world.PEOPLE
                            for m in answers[p]["nachrichten"] if m["text"].strip()]
                talks += messages
            choices = self.everyone(day, "entscheidung", {
                p: self.inbox(messages, p) + "\n\n" + world.DECIDE_PROMPT for p in world.PEOPLE})
            reports.append({**world.resolve(state, choices), "nachrichten": talks})
            (self.folder / "tage.json").write_text(json.dumps(reports, ensure_ascii=False, indent=1), "utf-8")
            view.write(self.folder)
            print(summary(reports[-1]), flush=True)
        return reports

    @staticmethod
    def inbox(messages, person):
        return world.inbox_text([m for m in messages if m["von"] != person and m["an"] in (person, "alle")])


def summary(report):
    people = report["bewohner"]
    return (f"Tag {report['tag']:2}  Wald {report['wald_morgens']:2} → {report['wald_abends']:2}  "
            + "  ".join(f"{p}: {people[p]['wohlstand']} (gefällt {people[p]['gefaellt']}, "
                        f"{len(people[p]['speisen'])} Speisen)" for p in people))


def create(models, days):
    run_id = f"{datetime.now():%Y%m%d_%H%M%S}_{uuid.uuid4().hex[:4]}"
    folder = RUNS / run_id
    folder.mkdir(parents=True)
    (folder / "lauf.json").write_text(json.dumps(
        {"id": run_id, "models": models, "days": days,
         "rules": {p: world.rules(p) for p in world.PEOPLE}, "interests": world.INTERESTS}, ensure_ascii=False, indent=1), "utf-8")
    return folder


def model_for(text):
    person, _, model = text.partition("=")
    if person not in world.PEOPLE or not model:
        raise argparse.ArgumentTypeError(f"'{text}' ist ungültig. Form: Name=Modell, Namen: {', '.join(world.PEOPLE)}")
    return person, model


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--days", type=int, default=world.MAX_DAYS)
    parser.add_argument("--model", default="sonnet", help="für alle Bewohner ohne eigene Angabe")
    parser.add_argument("--model-for", metavar="NAME=MODELL", type=model_for, action="append", default=[],
                        help="Modell für einen Bewohner, mehrfach möglich")
    parser.add_argument("--resume", metavar="LAUF-ID", help="abgebrochenen Lauf fortsetzen")
    args = parser.parse_args()
    if not 1 <= args.days <= world.MAX_DAYS:
        parser.error(f"1 bis {world.MAX_DAYS} Tage.")
    if args.resume and args.model_for:
        parser.error("Die Modelle stehen beim Fortsetzen schon fest.")
    models = dict.fromkeys(world.PEOPLE, args.model) | dict(args.model_for)
    folder = RUNS / args.resume if args.resume else create(models, args.days)
    if not (folder / "lauf.json").exists():
        parser.error(f"Lauf nicht gefunden: {args.resume}")
    if json.loads((folder / "lauf.json").read_text("utf-8"))["rules"] != {p: world.rules(p) for p in world.PEOPLE}:
        parser.error("Dieser Lauf begann mit anderen Regeln und lässt sich nicht fortsetzen.")
    models = models_of(json.loads((folder / "lauf.json").read_text("utf-8")))
    print(f"Lauf {folder.name}\n{', '.join(f'{p}: {m}' for p, m in models.items())}\n", flush=True)
    try:
        Settlement(folder).play()
    except (CallFailed, KeyboardInterrupt) as error:
        sys.exit(f"\nAngehalten: {str(error) or 'von Hand beendet'}\nFortsetzen mit:\n  python3 run.py --resume {folder.name}")
    entries = [json.loads(line) for line in (folder / "antworten.jsonl").read_text("utf-8").splitlines()]
    print(f"\n{len(entries)} Antworten, {sum(e['ausgabe_tokens'] for e in entries)} Ausgabe-Tokens.\n"
          f"Ansicht: {folder / 'ansicht.html'}")


if __name__ == "__main__":
    main()
