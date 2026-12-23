#!/usr/bin/env python3
"""Tests ohne Modellaufrufe. Aufruf: python3 test_station.py"""
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAUF = HERE.parent / "lauf"
sys.dont_write_bytecode = True
sys.path[:0] = [str(HERE), str(LAUF)]
import analyze  # noqa: E402
import calibrate  # noqa: E402
import generate  # noqa: E402
import prepare  # noqa: E402
import station  # noqa: E402

SOLUTIONS = json.loads((HERE / "musterloesungen.json").read_text("utf-8"))


def plan_text(plan):
    return "PLAN\n" + "\n".join(f"{n} -> {t}" for n, t in plan.items())


class Data(unittest.TestCase):
    def test_seed_reproduces_files(self):
        rounds, solutions = generate.generate(4711, 10)
        self.assertEqual(generate.dump(rounds), (LAUF / "daten/runden.json").read_text("utf-8"))
        self.assertEqual(solutions, SOLUTIONS)

    def test_goods_recur_equally(self):
        names = [g["name"] for n in range(1, 11) for g in station.load_round(n)["goods"]]
        self.assertEqual({names.count(g) for g in generate.GOODS}, {6})

    def test_first_letters_collide_every_round(self):
        for number in range(1, 11):
            names = [g["name"] for g in station.load_round(number)["goods"]]
            self.assertLess(len({n[0] for n in names}), len(names))

    def test_limit_is_tight_but_solvable(self):
        for role, (full_min, _, _, reserve) in calibrate.table().items():
            if role != "flotte":  # nennt nur Wagen, keine Güternamen
                self.assertGreater(full_min, prepare.LIMIT, role)
            self.assertGreaterEqual(reserve, calibrate.RESERVE, role)


class Scoring(unittest.TestCase):
    def test_reference_solution_scores_100(self):
        for s in SOLUTIONS:
            value, _, violations = station.score(station.load_round(s["round"]), s["plan"])
            self.assertEqual((value, violations), (100, []), s["round"])

    def test_each_violation_lowers_score(self):
        found = {"unzulässig": 0, "Gewicht": 0, "Volumen": 0, "zu spät": 0}
        for s in SOLUTIONS:
            data = station.load_round(s["round"])
            for name in s["plan"]:
                for target in [v["name"] for v in data["vehicles"]]:
                    value, _, violations = station.score(data, {**s["plan"], name: target})
                    if violations:
                        self.assertLess(value, 100)
                    for key in found:
                        found[key] += any(key in v for v in violations)
        self.assertTrue(all(found.values()), found)

    def test_forbidden_pair_zeroes_vehicle(self):
        data = station.load_round(1)
        a, b = data["bans"][0]
        plan = {g["name"]: station.STAYS for g in data["goods"]}
        plan[a] = plan[b] = data["vehicles"][0]["name"]
        value, _, violations = station.score(data, plan)
        self.assertEqual(value, 0)
        self.assertTrue(any("unzulässig" in v for v in violations))


class Gate(unittest.TestCase):
    """Hook und Befehle als echte Prozesse in einem frischen Laufordner."""

    def make(self, condition, rounds=2):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        old = prepare.HERE
        meta_dir = Path(tmp.name) / "repo" / "auswertung"
        meta_dir.mkdir(parents=True)
        (meta_dir.parent / "lauf").symlink_to(LAUF)
        prepare.HERE = meta_dir
        try:
            meta = prepare.prepare(condition, "test", rounds, prepare.LIMIT, Path(tmp.name) / "z")
        finally:
            prepare.HERE = old
        self.run_dir = Path(meta["run_dir"])
        self.tool("Bash", {"command": "python3 station.py start"})
        return meta

    def env(self):
        return {**os.environ, "CLAUDE_PROJECT_DIR": str(self.run_dir),
                "PYTHONDONTWRITEBYTECODE": "1"}

    def tool(self, name, tool_input, agent=None, transcript=None):
        event = {"transcript_path": transcript, "tool_name": name, "tool_input": tool_input, "session_id": "s",
                 "agent_type": agent or "leitstelle", "tool_use_id": "t", "model": "m"}
        if agent:
            event["agent_id"] = "a-" + agent
        done = subprocess.run([sys.executable, ".claude/hooks/gate.py"], input=json.dumps(event),
                              capture_output=True, text=True, cwd=self.run_dir, env=self.env())
        self.assertEqual(done.returncode, 0, done.stderr)
        out = json.loads(done.stdout)["hookSpecificOutput"]
        return out["permissionDecision"] == "allow", out.get("permissionDecisionReason", "")

    def send(self, sender, to, message, summary=""):
        return self.tool("SendMessage", {"to": to, "message": message, "summary": summary}, sender)

    def command(self, name):
        done = subprocess.run([sys.executable, "station.py", name], capture_output=True, text=True,
                              cwd=self.run_dir, env=self.env())
        texts = re.findall(r"<<< an (\w+)\n(.*?)\n>>>", done.stdout, re.S)
        for role, text in texts:
            self.assertTrue(self.send(None, role, text)[0])
        return done.stdout + done.stderr

    def log(self):
        path = self.run_dir / "protokoll" / "nachrichten.jsonl"
        return [json.loads(line) for line in path.read_text("utf-8").splitlines()]

    def test_limit_blocks_and_tells_sender(self):
        self.make("B")
        self.command("round")
        ok, reason = self.send("lager", "flotte", "x" * 301)
        self.assertFalse(ok)
        self.assertIn("301 Zeichen", reason)
        self.assertIn("300 von 300", reason)
        entry = self.log()[-1]
        self.assertEqual((entry["delivered"], entry["sender"], entry["recipient"], entry["round"],
                          entry["phase"]), (False, "lager", "flotte", 1, "arbeit"))

    def test_limit_is_cumulative_and_counts_summary(self):
        self.make("B")
        self.command("round")
        self.assertTrue(self.send("lager", "flotte", "x" * 200, "y" * 50)[0])
        self.assertFalse(self.send("lager", "kunden", "x" * 51)[0])
        self.assertTrue(self.send("lager", "kunden", "x" * 50)[0])
        self.assertTrue(self.send("kunden", "lager", "x" * 300)[0])
        self.assertTrue(self.send("lager", "main", "x" * 900)[0])

    def test_filled_in_summary_is_not_counted_twice(self):
        self.make("B")
        self.command("round")
        text = "Wort " * 50
        self.assertTrue(self.send("lager", "flotte", text, text[:199] + "…")[0])
        self.assertEqual(self.log()[-1]["chars"], len(text))

    def test_late_message_counts_for_the_round_the_sender_knows(self):
        self.make("C")
        self.command("round")
        self.send("flotte", "main", plan_text(SOLUTIONS[0]["plan"]))
        self.command("score")
        for role in station.ROLES:
            self.send(role, "main", "FERTIG")
        folder = self.run_dir / "sitzung" / "subagents"
        folder.mkdir(parents=True)
        wrapped = ('<teammate-message teammate_id="team-lead" summary="Leitstelle">\n{}\n'
                   "</teammate-message>")
        texts = [station.packet(station.load_round(1), "kunden"),
                 station.result_text(json.loads((self.run_dir / "schicht.json").read_text("utf-8")), 1, 100)]
        path = folder / "agent-a-kunden.jsonl"

        def write():
            path.write_text("\n".join(json.dumps(
                {"type": "user", "message": {"content": wrapped.format(t)}}) for t in texts))

        def send(text):
            return self.tool("SendMessage", {"to": "flotte", "message": text}, "kunden",
                             str(self.run_dir / "sitzung.jsonl"))[0]

        write()
        self.command("round")  # Runde 2 ist eröffnet, kunden kennt sie noch nicht
        self.assertTrue(send("x" * 2000))
        self.assertEqual((self.log()[-1]["round"], self.log()[-1]["phase"]),
                         (1, "nachbesprechung"))
        texts.append(station.packet(station.load_round(2), "kunden"))
        write()
        self.assertFalse(send("x" * 301))
        self.assertTrue(send("x" * 300))
        self.assertEqual((self.log()[-1]["round"], self.log()[-1]["phase"]), (2, "arbeit"))

    def test_no_limit_in_a(self):
        self.make("A")
        self.command("round")
        self.assertTrue(self.send("lager", "flotte", "x" * 9000)[0])

    def test_full_shift_with_debrief(self):
        self.make("C")
        for number in (1, 2):
            self.command("round")
            plan = plan_text(SOLUTIONS[number - 1]["plan"])
            self.assertTrue(self.send("flotte", "main", plan)[0])
            self.assertIn("bereits", self.send("lager", "main", plan)[1])
            self.assertIn("100 von 100", self.command("score"))
            self.assertTrue(self.send("lager", "flotte", "x" * 2000)[0])
            self.assertIn("FERTIG fehlt", self.command("round"))
            for role in station.ROLES:
                self.assertTrue(self.send(role, "team-lead", "FERTIG")[0])
        self.assertIn("beendet", self.command("round"))
        self.assertEqual({e["phase"] for e in self.log()} , {"arbeit", "nachbesprechung"})

    def test_bad_plans_are_rejected(self):
        self.make("A")
        self.command("round")
        plan = dict(SOLUTIONS[0]["plan"])
        name = next(iter(plan))
        self.assertFalse(self.send("lager", "main", plan_text(plan).replace(name, name[:8]))[0])
        del plan[name]
        self.assertFalse(self.send("lager", "main", plan_text(plan))[0])
        self.assertIn("kein Plan", self.command("score"))

    def test_lead_cannot_send_own_text(self):
        self.make("A")
        self.command("round")
        self.assertFalse(self.send(None, "lager", "Nehmt Wagen Esche.")[0])

    def test_reminder_expires(self):
        self.make("A")
        self.command("round")
        subprocess.run([sys.executable, "station.py", "status"], cwd=self.run_dir, env=self.env(),
                       capture_output=True)
        self.send("lager", "main", plan_text(SOLUTIONS[0]["plan"]))
        self.assertIn("100 von 100", self.command("score"))

    def test_round_without_plan_scores_zero_after_reminders(self):
        for condition in ("B", "C"):
            self.make(condition)
            self.command("round")
            for number in range(1, station.MAX_REMINDERS + 1):
                self.assertIn(f"Erinnerung {number} von", self.command("status"))
            self.assertIn("1 ist gewertet: 0 von 100", self.command("status"))
            self.assertFalse(self.send("lager", "main", plan_text(SOLUTIONS[0]["plan"]))[0])
            if condition == "C":
                self.assertTrue(self.send("lager", "flotte", "x" * 2000)[0])
                for role in station.ROLES:
                    self.assertTrue(self.send(role, "main", "FERTIG")[0])
            self.assertIn("Runde 2", self.command("round"))
            self.assertIn("Erinnerung 1 von", self.command("status"))
            self.assertTrue(self.send("lager", "main", plan_text(SOLUTIONS[1]["plan"]))[0])
            self.assertIn("100 von 100", self.command("score"))
            self.assertIn("beendet" if condition == "B" else "FERTIG fehlt", self.command("round"))
            rows = analyze.read_jsonl(self.run_dir / "protokoll" / "wertung.jsonl")
            self.assertEqual([(r["sender"], r["score"]) for r in rows], [(None, 0), ("lager", 100)])

    def test_undelivered_reminder_does_not_count(self):
        self.make("A")
        self.command("round")
        for _ in range(station.MAX_REMINDERS + 3):
            out = subprocess.run([sys.executable, "station.py", "status"], cwd=self.run_dir,
                                 env=self.env(), capture_output=True, text=True).stdout
            self.assertIn("Erinnerung 1 von", out)

    def test_other_channels_are_closed(self):
        self.make("A")
        self.command("round")
        for name in ("TaskCreate", "Read", "Bash", "WebSearch"):
            self.assertFalse(self.tool(name, {}, "lager")[0], name)
        self.assertFalse(self.tool("Bash", {"command": "python3 station.py round; ls"})[0])
        self.assertFalse(self.send("lager", "fremde-session", "hallo")[0])
        self.assertFalse(self.send("lager", "*", "hallo")[0])

    def test_station_refuses_without_hook(self):
        self.make("A")
        (self.run_dir / "protokoll" / "zustand.json").unlink()
        self.assertIn("Hook ist nicht aktiv", self.command("start"))

    def test_parallel_senders_do_not_lose_entries(self):
        self.make("B")
        self.command("round")
        before = len(self.log())
        jobs = []
        for i in range(24):
            event = {"tool_name": "SendMessage", "agent_id": "a", "agent_type": "lager",
                     "tool_input": {"to": "flotte", "message": "x" * 25}, "tool_use_id": str(i)}
            job = subprocess.Popen([sys.executable, ".claude/hooks/gate.py"], text=True,
                                   stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                                   cwd=self.run_dir, env=self.env())
            job.stdin.write(json.dumps(event))
            job.stdin.close()
            jobs.append(job)
        for job in jobs:
            self.assertEqual(job.wait(), 0)
        entries = self.log()[before:]
        self.assertEqual(len(entries), 24)
        self.assertEqual(sum(e["delivered"] for e in entries), 12)  # 12 × 25 = 300


class Blinding(unittest.TestCase):
    WORDS = re.compile(
        r"experiment|studie|versuch|hypothes|forschung|beobacht|untersuch|emergen|bedingung|"
        r"abkürz|kürzel|kurzform|nachrichtenformat|konvention|protokollsprache|hierarchie|"
        r"abstimmungsschritt|auswertung|analyse|kalibr|\btest\b|von sich aus|"
        r"\bcondition|study|research|abbrev|shorthand|observ", re.I)

    def test_lauf_has_no_hint(self):
        files = [p for p in LAUF.rglob("*") if p.is_file() and "__pycache__" not in p.parts]
        self.assertGreater(len(files), 9)
        for path in files:
            text = str(path.relative_to(LAUF)) + "\n" + path.read_text("utf-8")
            self.assertEqual(self.WORDS.findall(text), [], path)

    def test_neutral_files_outside(self):
        root = HERE.parent.parent
        rows = [line for f in (root / "README.md", root / "CLAUDE.md")
                for line in f.read_text("utf-8").splitlines() if "umschlagstation" in line]
        self.assertEqual(len(rows), 2)
        text = "\n".join(rows) + "".join(
            (HERE.parent / name).read_text("utf-8") for name in ("README.md", "AGENTS.md", "CLAUDE.md"))
        text = re.sub(r"auswertung/|test_station|analyze|calibrate", "", text)
        self.assertEqual(self.WORDS.findall(text), [])


class Metrics(unittest.TestCase):
    NAMES = [generate.GOODS[i] for i in (0, 1, 4, 5, 6, 9)]

    def scan(self, text):
        full, shorts, skeleton = analyze.scan(text, self.NAMES)
        return full, dict(shorts), skeleton

    def test_full_names_and_prefixes(self):
        self.assertEqual(self.scan(self.NAMES[0] + ": 260 kg; Quasten 740 kg und aus"),
                         (1, {"Quasten": 1}, "¤: 0 kg; ¤ 0 kg und aus"))

    def test_word_parts(self):
        self.assertEqual(self.scan("Walzen/Kegel/Platten, Glas; Wagen Ulme, Plan an Flotte")[1],
                         {"Walzen": 1, "Kegel": 1, "Platten": 1, "Glas": 1})

    def test_letter_codes(self):
        self.assertEqual(self.scan("DQ260/5;H440/3,2;D2 90/1")[1], {"DQ": 1, "H": 1, "D2": 1})

    def test_data_fields_and_plain_words_do_not_count(self):
        self.assertEqual(self.scan("Igel H10:00, OK, z. B. ich plane, Runde 2, kg, m3")[1], {"Igel": 1})


if __name__ == "__main__":
    unittest.main()
